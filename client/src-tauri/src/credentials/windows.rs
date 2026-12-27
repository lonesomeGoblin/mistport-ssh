//! Windows-owned buffers are wiped and released by their original allocator.
//! Synchronous system UI and vault calls belong on a blocking worker.
use super::{Error, Secret, Target};
use std::{ffi::c_void, mem::MaybeUninit, ptr, slice};
use windows_sys::Win32::{
    Foundation::{ERROR_CANCELLED, ERROR_NOT_FOUND, ERROR_SUCCESS, GetLastError},
    Security::Credentials::{
        CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PACK_GENERIC_CREDENTIALS, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC, CREDENTIALW, CREDUI_INFOW, CREDUI_MAX_MESSAGE_LENGTH,
        CREDUI_MAX_USERNAME_LENGTH, CREDUIWIN_CHECKBOX, CREDUIWIN_GENERIC, CredFree,
        CredPackAuthenticationBufferW, CredReadW, CredUIPromptForWindowsCredentialsW,
        CredUnPackAuthenticationBufferW, CredWriteW,
    },
    System::Com::CoTaskMemFree,
};
use zeroize::{Zeroize, Zeroizing};

// Generic credential blobs use our own v1 encoding: UTF-8 without a terminator.
const MAX_BYTES: usize = CRED_MAX_CREDENTIAL_BLOB_SIZE as usize;
const LOGIN_UNITS: usize = CREDUI_MAX_USERNAME_LENGTH as usize + 1;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn checked_wide(buffer: &[u16]) -> Result<&[u16], Error> {
    let end = buffer
        .iter()
        .position(|&unit| unit == 0)
        .ok_or(Error::Invalid)?;
    if buffer[end..].iter().any(|&unit| unit != 0) {
        return Err(Error::Invalid);
    }
    Ok(&buffer[..end])
}

fn prompt_status(status: u32) -> Result<(), Error> {
    match status {
        ERROR_SUCCESS => Ok(()),
        ERROR_CANCELLED => Err(Error::Cancelled),
        _ => Err(Error::Unavailable),
    }
}

fn decode_password(units: &[u16]) -> Result<Zeroizing<String>, Error> {
    let units = checked_wide(units)?;
    if units.is_empty() || units.len() > MAX_BYTES {
        return Err(Error::Invalid);
    }
    // Each UTF-16 unit yields at most three UTF-8 bytes. Never reallocate a
    // partially decoded secret, even on a rejected surrogate or oversize input.
    let mut value = Zeroizing::new(String::with_capacity(units.len() * 3));
    for ch in char::decode_utf16(units.iter().copied()) {
        value.push(ch.map_err(|_| Error::Invalid)?);
    }
    if value.len() > MAX_BYTES {
        return Err(Error::Invalid);
    }
    Ok(value)
}

struct PromptBuffer {
    data: *mut c_void,
    size: u32,
}

impl Drop for PromptBuffer {
    fn drop(&mut self) {
        if !self.data.is_null() {
            // SAFETY: CredUI returns this size and exclusive COM allocation.
            // The packed buffer may contain uninitialized padding.
            unsafe {
                slice::from_raw_parts_mut(self.data.cast::<MaybeUninit<u8>>(), self.size as usize)
                    .zeroize();
                CoTaskMemFree(self.data);
            }
        }
    }
}

struct StoredCredential(*mut CREDENTIALW);

impl Drop for StoredCredential {
    fn drop(&mut self) {
        // SAFETY: Only constructed after successful CredReadW. Windows owns
        // a single block containing both the record and its writable blob.
        unsafe {
            let record = &*self.0;
            if !record.CredentialBlob.is_null() {
                slice::from_raw_parts_mut(
                    record.CredentialBlob,
                    record.CredentialBlobSize as usize,
                )
                .zeroize();
            }
            CredFree(self.0.cast());
        }
    }
}

unsafe fn matches_text(actual: *const u16, expected: &str) -> bool {
    !actual.is_null()
        && expected
            .encode_utf16()
            .chain([0])
            .enumerate()
            .all(|(i, unit)| {
                // SAFETY: Caller guarantees a terminated Windows string. Stop at
                // the first mismatch or the matching terminator, whichever comes first.
                unsafe { *actual.add(i) == unit }
            })
}

impl Target {
    fn submitted(
        &self,
        user: &[u16],
        domain: &[u16],
        password: &[u16],
        save: bool,
    ) -> Result<Secret, Error> {
        let user = checked_wide(user)?;
        let domain = checked_wide(domain)?;
        let login = domain
            .iter()
            .copied()
            .chain((!domain.is_empty()).then_some(b'\\' as u16))
            .chain(user.iter().copied());
        if user.is_empty() || !login.eq(self.user.encode_utf16()) {
            return Err(Error::Invalid);
        }
        Ok(Secret {
            value: decode_password(password)?,
            save_to: save.then(|| self.name.clone()),
        })
    }

    fn unpack(&self, buffer: &PromptBuffer, save: bool) -> Result<Secret, Error> {
        if buffer.data.is_null() || buffer.size == 0 {
            return Err(Error::Invalid);
        }
        let mut user = Zeroizing::new(vec![0u16; LOGIN_UNITS]);
        let mut domain = Zeroizing::new(vec![0u16; LOGIN_UNITS]);
        let mut password = Zeroizing::new(vec![0u16; MAX_BYTES + 1]);
        let mut user_len = user.len() as u32;
        let mut domain_len = domain.len() as u32;
        let mut password_len = password.len() as u32;
        // SAFETY: The packed input is alive. Each output has its own writable
        // buffer whose length includes room for a trailing UTF-16 NUL.
        let ok = unsafe {
            CredUnPackAuthenticationBufferW(
                0,
                buffer.data,
                buffer.size,
                user.as_mut_ptr(),
                &mut user_len,
                domain.as_mut_ptr(),
                &mut domain_len,
                password.as_mut_ptr(),
                &mut password_len,
            )
        };
        if ok == 0 {
            return Err(Error::Invalid);
        }
        self.submitted(&user, &domain, &password, save)
    }

    pub(crate) fn prompt(&self, hwnd: isize) -> Result<Secret, Error> {
        self.ask(hwnd, true)
    }

    pub(super) fn ask(&self, hwnd: isize, remember: bool) -> Result<Secret, Error> {
        let caption = wide("雾港 SSH · Mistport SSH");
        let message = wide(&self.message);
        if hwnd == 0 || message.len() > CREDUI_MAX_MESSAGE_LENGTH as usize {
            return Err(Error::Invalid);
        }
        let info = CREDUI_INFOW {
            cbSize: size_of::<CREDUI_INFOW>() as u32,
            hwndParent: hwnd as *mut c_void,
            pszMessageText: message.as_ptr(),
            pszCaptionText: caption.as_ptr(),
            ..Default::default()
        };
        let user = wide(&self.user);
        let mut initial = vec![0u8; 4096];
        let mut size = initial.len() as u32;
        // SAFETY: The preset contains only a terminated login and empty password.
        // Its fixed capacity covers the profile's 128-character username limit.
        let ok = unsafe {
            CredPackAuthenticationBufferW(
                CRED_PACK_GENERIC_CREDENTIALS,
                user.as_ptr(),
                [0u16].as_ptr(),
                initial.as_mut_ptr(),
                &mut size,
            )
        };
        if ok == 0 || size == 0 || size as usize > initial.len() {
            return Err(Error::Unavailable);
        }
        let mut output = PromptBuffer {
            data: ptr::null_mut(),
            size: 0,
        };
        let mut package = 0;
        let mut save = 0;
        // SAFETY: Info, strings and preset remain valid until the modal call
        // returns. CredUI owns the dialog. Its output is guarded on every exit.
        let status = unsafe {
            CredUIPromptForWindowsCredentialsW(
                &info,
                0,
                &mut package,
                initial.as_ptr().cast(),
                size,
                &mut output.data,
                &mut output.size,
                &mut save,
                CREDUIWIN_GENERIC | if remember { CREDUIWIN_CHECKBOX } else { 0 },
            )
        };
        prompt_status(status)?;
        self.unpack(&output, remember && save != 0)
    }

    pub(crate) fn read(&self) -> Result<Option<Secret>, Error> {
        let name = wide(&self.name);
        let mut raw = ptr::null_mut();
        // SAFETY: Look up exactly one generic target, never enumerate the vault.
        if unsafe { CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut raw) } == 0 {
            // SAFETY: Read this thread's last error immediately after failure.
            return if unsafe { GetLastError() } == ERROR_NOT_FOUND {
                Ok(None)
            } else {
                Err(Error::Unavailable)
            };
        }
        if raw.is_null() {
            return Err(Error::Invalid);
        }
        let owned = StoredCredential(raw);
        // SAFETY: A successful CredReadW guarantees a valid record, terminated
        // strings and a blob of the specified size, all alive until CredFree.
        unsafe { self.parse_record(&*owned.0).map(Some) }
    }

    // SAFETY: The caller must supply a live Windows credential with each
    // non-null string terminated and each non-null blob valid for its length.
    unsafe fn parse_record(&self, record: &CREDENTIALW) -> Result<Secret, Error> {
        let bytes = unsafe {
            if record.Type != CRED_TYPE_GENERIC
                || record.Persist != CRED_PERSIST_LOCAL_MACHINE
                || !matches_text(record.TargetName, &self.name)
                || !matches_text(record.UserName, &self.user)
                || record.CredentialBlob.is_null()
                || !(1..=CRED_MAX_CREDENTIAL_BLOB_SIZE).contains(&record.CredentialBlobSize)
            {
                return Err(Error::Invalid);
            }
            slice::from_raw_parts(record.CredentialBlob, record.CredentialBlobSize as usize)
        };
        stored_password(bytes)
    }

    pub(super) fn write(&self, secret: &Secret) -> Result<(), Error> {
        let mut name = wide(&self.name);
        let mut user = wide(&self.user);
        let mut bytes = Zeroizing::new(secret.expose().as_bytes().to_vec());
        let record = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: name.as_mut_ptr(),
            UserName: user.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            CredentialBlob: bytes.as_mut_ptr(),
            CredentialBlobSize: bytes.len() as u32,
            ..Default::default()
        };
        // SAFETY: All three owned buffers outlive the synchronous CredWriteW.
        if unsafe { CredWriteW(&record, 0) } == 0 {
            return Err(Error::Unavailable);
        }
        Ok(())
    }
}

fn stored_password(bytes: &[u8]) -> Result<Secret, Error> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES || bytes.contains(&0) {
        return Err(Error::Invalid);
    }
    let text = str::from_utf8(bytes).map_err(|_| Error::Invalid)?;
    Ok(Secret {
        value: Zeroizing::new(text.to_owned()),
        save_to: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::tests::{key, profile};

    const API: &str = "https://api.example.com/v1/chat/completions";

    fn target() -> Target {
        Target {
            name: "synthetic".into(),
            user: "demo".into(),
            message: String::new(),
        }
    }

    #[cfg(feature = "hosted-vault-test")]
    mod installed;
    mod migration;

    #[cfg(feature = "hosted-vault-test")]
    fn require_disposable_runner() {
        for (key, expected) in [
            ("GITHUB_ACTIONS", "true"),
            ("GITHUB_REPOSITORY", "lonesomeGoblin/mistport-ssh"),
            ("GITHUB_EVENT_NAME", "push"),
            ("GITHUB_REF", "refs/heads/develop"),
            ("MISTPORT_VAULT_RUNNER", "github-hosted"),
        ] {
            assert!(
                std::env::var(key).as_deref() == Ok(expected),
                "refusing vault access"
            );
        }
    }

    #[cfg(feature = "hosted-vault-test")]
    struct Cleanup {
        name: Vec<u16>,
        must_exist: bool,
    }
    #[cfg(feature = "hosted-vault-test")]
    impl Cleanup {
        fn for_empty(target: &Target) -> Self {
            assert!(target.read().unwrap().is_none());
            Self {
                name: wide(&target.name),
                must_exist: false,
            }
        }
    }
    #[cfg(feature = "hosted-vault-test")]
    impl Drop for Cleanup {
        fn drop(&mut self) {
            use windows_sys::Win32::Security::Credentials::CredDeleteW;
            // SAFETY: The terminated, random name was checked empty before
            // exercising even the paths that must never create a record.
            if unsafe { CredDeleteW(self.name.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
                // SAFETY: Capture this thread's last error immediately.
                if unsafe { GetLastError() } == ERROR_NOT_FOUND && !self.must_exist {
                    return;
                }
                if std::thread::panicking() {
                    eprintln!("temporary credential cleanup failed");
                } else {
                    panic!("temporary credential cleanup failed");
                }
            }
        }
    }

    #[cfg(feature = "hosted-vault-test")]
    impl Target {
        // The caller can reconstruct only API targets inside this random
        // namespace. Keep cleanup alive until the last network assertion.
        pub(crate) fn hosted_api_fixture(
            endpoint: &str,
            model: &str,
            value: &str,
        ) -> (impl Fn(&str, &str) -> Self, impl Drop) {
            require_disposable_runner();
            let namespace = format!("MistportSSH:test:{}", uuid::Uuid::new_v4());
            let scoped = move |url: &str, name: &str| {
                let mut target = Self::api(url, name, tauri::is_dev()).unwrap();
                target.name = format!("{namespace}:{}", target.name);
                target
            };
            let target = scoped(endpoint, model);
            let mut cleanup = Cleanup::for_empty(&target);
            let key = target
                .unpack(&packed_input("API-Key", value), true)
                .unwrap();
            target.persist(&key).unwrap();
            cleanup.must_exist = true;
            (scoped, cleanup)
        }
    }

    // Only random test names on a disposable runner may reach the vault.
    // It is absent from normal builds, including the default test suite.
    #[cfg(feature = "hosted-vault-test")]
    #[test]
    fn hosted_vault_round_trip() {
        require_disposable_runner();

        // Even a regression in the scope builder must not select a real record.
        let namespace = format!("MistportSSH:test:{}", uuid::Uuid::new_v4());
        let isolated = |mut target: Target| {
            target.name = format!("{namespace}:{}", target.name);
            target
        };
        let destination = isolated(Target::new(&profile(), &key(), None, false).unwrap());
        let other = isolated(Target::api(API, "model-a", false).unwrap());
        assert_ne!(destination.name, other.name);
        let input = |save| {
            let value = Zeroizing::new(format!("雾港🌫{}", uuid::Uuid::new_v4()));
            destination
                .unpack(&packed_input(&destination.user, &value), save)
                .unwrap()
        };
        let mut cleanup = Cleanup::for_empty(&destination);
        let mut other_cleanup = Cleanup::for_empty(&other);
        destination.persist(&input(false)).unwrap();
        assert!(destination.read().unwrap().is_none());

        let initial = input(true);
        assert_eq!(other.persist(&initial), Err(Error::Invalid));
        assert!(other.read().unwrap().is_none());
        assert!(destination.read().unwrap().is_none());

        destination.persist(&initial).unwrap();
        cleanup.must_exist = true;
        let stored = destination.read().unwrap().unwrap();
        assert!(!stored.should_save());
        assert!(stored.expose() == initial.expose());
        let wrong_user = Target {
            name: destination.name.clone(),
            user: "different".into(),
            ..target()
        };
        assert!(matches!(wrong_user.read(), Err(Error::Invalid)));

        let token = Zeroizing::new(uuid::Uuid::new_v4().to_string());
        let api_secret = other
            .unpack(&packed_input("API-Key", &token), true)
            .unwrap();
        assert_eq!(destination.persist(&api_secret), Err(Error::Invalid));
        assert!(destination.read().unwrap().unwrap().expose() == initial.expose());
        assert!(other.read().unwrap().is_none());

        other.persist(&api_secret).unwrap();
        other_cleanup.must_exist = true;
        let saved = other.read().unwrap().unwrap();
        assert!(!saved.should_save() && saved.expose() == token.as_str());
        assert!(destination.read().unwrap().unwrap().expose() == initial.expose());

        let updated = input(true);
        destination.persist(&updated).unwrap();
        let stored = destination.read().unwrap().unwrap();
        assert!(stored.expose() == updated.expose() && stored.expose() != initial.expose());
        assert!(other.read().unwrap().unwrap().expose() == token.as_str());
        drop(cleanup);
        assert!(other.read().unwrap().unwrap().expose() == token.as_str());
        drop(other_cleanup);
        assert!(destination.read().unwrap().is_none());
        assert!(other.read().unwrap().is_none());
    }

    fn packed_input(login: &str, value: &str) -> PromptBuffer {
        use windows_sys::Win32::System::Com::CoTaskMemAlloc;

        let user = wide(login);
        let password = Zeroizing::new(wide(value));
        // Match the documented CredUI allocator so PromptBuffer owns the
        // whole allocation even if packing fails or the test panics.
        let capacity = 4096;
        let mut buffer = PromptBuffer {
            // SAFETY: Nonzero size. The pointer is checked before first use.
            data: unsafe { CoTaskMemAlloc(capacity) },
            size: capacity as u32,
        };
        assert!(!buffer.data.is_null());
        let mut used = buffer.size;
        // SAFETY: Both strings are terminated. The output has exactly
        // capacity writable bytes and is never shared with the system vault.
        let ok = unsafe {
            std::ptr::write_bytes(buffer.data.cast::<u8>(), 0, capacity);
            CredPackAuthenticationBufferW(
                CRED_PACK_GENERIC_CREDENTIALS,
                user.as_ptr(),
                password.as_ptr(),
                buffer.data.cast(),
                &mut used,
            )
        };
        assert_ne!(ok, 0);
        assert!((1..=buffer.size).contains(&used));
        buffer.size = used;
        buffer
    }

    #[test]
    fn native_generic_buffer_round_trip_does_not_touch_the_vault() {
        let destination = target();
        let temporary = Zeroizing::new(format!("雾港🌫{}", uuid::Uuid::new_v4()));
        let buffer = packed_input(&destination.user, &temporary);
        let decoded = destination.unpack(&buffer, false).unwrap();
        assert!(!decoded.should_save());
        assert!(decoded.expose() == temporary.as_str());
    }

    #[test]
    fn native_password_consent_cannot_follow_a_changed_route() {
        let mut host = profile();
        host.user = "测试用户".into();
        let direct = Target::new(&host, &key(), None, false).unwrap();
        let value = Zeroizing::new(format!("雾港🌫{}", uuid::Uuid::new_v4()));
        let input = packed_input(&host.user, &value);
        let password = direct.unpack(&input, true).unwrap();
        assert!(password.expose() == value.as_str());
        assert_eq!(direct.authorize_save(&password), Ok(true));

        let mut gate = profile();
        gate.id = "2".repeat(32);
        gate.host = "hop.example".into();
        host.jump.clone_from(&gate.id);
        let via = Target::new(&host, &key(), Some((&gate, &key())), false).unwrap();
        assert_eq!(via.authorize_save(&password), Err(Error::Invalid));
        let hop = Target::new(&gate, &key(), None, false).unwrap();
        assert!(matches!(hop.unpack(&input, true), Err(Error::Invalid)));
    }

    #[test]
    fn native_api_consent_requires_the_original_destination_model_and_build() {
        let api = Target::api(API, "model-a", false).unwrap();
        let token = Zeroizing::new(uuid::Uuid::new_v4().to_string());
        let input = packed_input("API-Key", &token);
        let once = api.unpack(&input, false).unwrap();
        assert_eq!(api.authorize_save(&once), Ok(false));
        let saved = api.unpack(&input, true).unwrap();
        assert!(saved.expose() == token.as_str());
        assert_eq!(api.authorize_save(&saved), Ok(true));
        for changed in [
            Target::api(API, "model-a", true),
            Target::api(API, "model-b", false),
            Target::api(
                "https://api.example.com/v2/chat/completions",
                "model-a",
                false,
            ),
        ] {
            assert_eq!(changed.unwrap().authorize_save(&saved), Err(Error::Invalid));
        }
        let wrong = packed_input("api-key", &token);
        assert!(matches!(api.unpack(&wrong, true), Err(Error::Invalid)));
    }

    #[test]
    fn one_time_native_passphrase_unlocks_an_encrypted_identity() {
        use ssh_key::{Algorithm, PrivateKey};

        let identity = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap();
        let value = Zeroizing::new(format!("临时🌫{}", uuid::Uuid::new_v4()));
        let encrypted = identity
            .encrypt(&mut rand::rng(), value.as_bytes())
            .unwrap();
        let prompt = Target {
            name: String::new(),
            ..target()
        };
        let input = packed_input(&prompt.user, &value);
        let passphrase = prompt.unpack(&input, false).unwrap();
        assert!(!passphrase.should_save());
        let unlocked = encrypted.decrypt(passphrase.expose()).unwrap();
        assert_eq!(unlocked.public_key(), identity.public_key());
    }

    #[test]
    fn synthetic_records_must_match_the_exact_local_generic_target() {
        let destination = target();
        let mut name = wide(&destination.name);
        let mut user = wide(&destination.user);
        let mut bytes = [b'x'; 4];
        let record = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: name.as_mut_ptr(),
            UserName: user.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            CredentialBlob: bytes.as_mut_ptr(),
            CredentialBlobSize: bytes.len() as u32,
            ..Default::default()
        };
        // SAFETY: Only local synthetic arrays are passed here. The clones
        // below keep the same allocated extent or explicitly use null.
        let accepts = |item: &CREDENTIALW| unsafe { destination.parse_record(item).is_ok() };
        assert!(accepts(&record));
        let mut other = wide("other");
        for invalid in [
            CREDENTIALW { Type: 0, ..record },
            CREDENTIALW {
                Persist: 0,
                ..record
            },
            CREDENTIALW {
                TargetName: other.as_mut_ptr(),
                ..record
            },
            CREDENTIALW {
                UserName: other.as_mut_ptr(),
                ..record
            },
            CREDENTIALW {
                CredentialBlob: ptr::null_mut(),
                ..record
            },
            CREDENTIALW {
                CredentialBlobSize: 0,
                ..record
            },
        ] {
            assert!(!accepts(&invalid));
        }
    }

    #[test]
    fn prompt_errors_and_changed_logins_fail_closed() {
        assert_eq!(prompt_status(ERROR_SUCCESS), Ok(()));
        assert_eq!(prompt_status(ERROR_CANCELLED), Err(Error::Cancelled));
        assert_eq!(prompt_status(5), Err(Error::Unavailable));
        let target = target();
        let input = wide(&"x".repeat(4));
        assert!(target.submitted(&wide("Demo"), &[0], &input, true).is_err());
        assert!(
            target
                .submitted(&wide("demo"), &wide("ACME"), &input, true)
                .is_err()
        );
        assert!(target.submitted(&wide("demo"), &[0], &[0], true).is_err());
    }

    #[test]
    fn only_explicit_consent_is_bound_to_the_same_target() {
        let target = target();
        let text = "雾🌫".repeat(3);
        for save in [false, true] {
            let secret = target
                .submitted(&wide("demo"), &[0], &wide(&text), save)
                .unwrap();
            assert_eq!(secret.should_save(), save);
            assert!(secret.expose() == text);
            assert_eq!(target.authorize_save(&secret), Ok(save));
            if save {
                let other = Target {
                    name: "other".into(),
                    ..self::target()
                };
                assert_eq!(other.authorize_save(&secret), Err(Error::Invalid));
            }
        }
        let from_vault = stored_password(text.as_bytes()).unwrap();
        assert!(!from_vault.should_save());
        assert!(from_vault.expose() == text);
    }

    #[test]
    fn rejects_damaged_or_oversized_buffers_without_truncation() {
        for invalid in [&[0xd800, 0][..], &[97, 0, 98], &[97]] {
            assert!(decode_password(invalid).is_err());
        }
        for bad in [&[][..], &[0xff], &[97, 0, 98]] {
            assert!(stored_password(bad).is_err());
        }
        assert!(decode_password(&wide(&"a".repeat(MAX_BYTES))).is_ok());
        assert!(decode_password(&wide(&"雾".repeat(MAX_BYTES / 3 + 1))).is_err());
        assert!(stored_password(&vec![1; MAX_BYTES + 1]).is_err());
    }
}
