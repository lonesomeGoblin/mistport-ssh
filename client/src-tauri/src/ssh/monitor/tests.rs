use super::*;

const WITHOUT_GPU: &str = "MISTPORT_MONITOR_V1
cpu 110 2 40 824 24 0 0 0
mem 8192000 4096000
disk 102400000 30720000
net 1048576 524288
uptime 54321.03
kernel 6.8.0-test
proc 123 117.5 40960 worker
proc 42 2.0 8192 agent
END\n";

fn data(text: &str) -> ChannelMsg {
    ChannelMsg::Data {
        data: text.as_bytes().to_vec().into(),
    }
}

#[test]
fn fragmented_sample_and_unavailable_gpu() {
    let mut out = Output::default();
    for block in WITHOUT_GPU.as_bytes().chunks(3) {
        out.receive(ChannelMsg::Data {
            data: block.to_vec().into(),
        })
        .unwrap();
    }
    out.receive(ChannelMsg::Eof).unwrap();
    out.receive(ChannelMsg::ExitStatus { exit_status: 0 })
        .unwrap();
    let sample = out.finish().unwrap();
    assert_eq!((sample.cpu_total, sample.cpu_idle), (Some(1000), Some(848)));
    assert_eq!(
        (sample.mem_total, sample.mem_available),
        (Some(8192000), Some(4096000))
    );
    assert_eq!(
        (sample.disk_total, sample.disk_used),
        (Some(102400000), Some(30720000))
    );
    assert_eq!((sample.rx, sample.tx), (Some(1048576), Some(524288)));
    assert_eq!(sample.uptime, Some(54321.03));
    assert_eq!(sample.kernel.as_deref(), Some("6.8.0-test"));
    assert_eq!(sample.gpu, None);
    assert_eq!(sample.processes.len(), 2);
    let p = &sample.processes[0];
    assert_eq!(
        (p.pid, p.cpu, p.memory, p.name.as_str()),
        (123, 117.5, 40960, "worker")
    );
}

fn framed(row: &str) -> Result<Sample, Fault> {
    parse(format!("MISTPORT_MONITOR_V1\n{row}\nEND\n").as_bytes())
}

#[test]
fn partial_samples_distinguish_missing_values_from_zero() {
    let sample = framed("gpu 0.0\nnet 0 0").unwrap();
    assert_eq!(sample.gpu, Some(0.0));
    assert_eq!(sample.rx, Some(0));
    assert_eq!(sample.cpu_total, None);
    assert_eq!(sample.mem_available, None);
    assert!(sample.processes.is_empty());
    assert_eq!(
        parse(b"MISTPORT_MONITOR_V1\nEND\n").err(),
        Some(Fault::Unsupported)
    );
}

#[test]
fn invalid_or_unsafe_sample_is_never_forwarded() {
    for invalid in [
        "gpu 101",
        "gpu -1",
        "gpu NaN",
        "gpu 1e2",
        "gpu 0\ngpu 1",
        "uptime 1.2.3",
        "cpu 1 2 3",
        "cpu 9007199254740991 1 0 0 0 0 0 0",
        "net 9007199254740992 0",
        "mem 256 257",
        "disk 0 0",
        "kernel x\u{202e}y",
        "proc 0 0 5 foo",
        "proc 3 1 4 bad\u{1b}",
        "proc 4 1 0 x\nproc 4 1 0 x",
        "proc 3 1 4 name --arg",
        "proc 9 infinity 4 x",
        "banner",
        "END\nnet 1 2",
    ] {
        assert_eq!(framed(invalid).err(), Some(Fault::Protocol), "{invalid:?}");
    }
    let many = (1..=11)
        .map(|id| format!("proc {id} 0 1 task"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(framed(&many).err(), Some(Fault::Protocol));
    assert_eq!(parse(b"bad\xff").err(), Some(Fault::Protocol));
    assert_eq!(
        parse(b"MISTPORT_MONITOR_V1\nnet 1 2\n").err(),
        Some(Fault::Protocol)
    );
}

#[test]
fn incomplete_exit_and_excess_output_fail_closed() {
    let mut out = Output::default();
    out.receive(data(WITHOUT_GPU)).unwrap();
    assert_eq!(out.finish().err(), Some(Fault::Protocol));
    let mut out = Output::default();
    assert_eq!(
        out.receive(ChannelMsg::ExitStatus { exit_status: 69 }),
        Err(Fault::Unsupported)
    );
    let mut out = Output::default();
    out.receive(ChannelMsg::ExtendedData {
        data: vec![0; MAX_BYTES].into(),
        ext: 1,
    })
    .unwrap();
    assert!(out.bytes.is_empty());
    assert_eq!(out.receive(data("x")), Err(Fault::Protocol));
    let mut out = Output::default();
    assert_eq!(
        out.receive(data(&"x".repeat(MAX_BYTES + 1))),
        Err(Fault::Protocol)
    );
    out.receive(ChannelMsg::Eof).unwrap();
    assert_eq!(out.receive(data("more")), Err(Fault::Protocol));
}

#[tokio::test]
async fn unrelated_session_is_unavailable() {
    let id = uuid::Uuid::new_v4().to_string();
    assert_eq!(
        read(&Sessions::default(), &id).await.err(),
        Some(Fault::Unavailable)
    );
}

// Use an in-memory SSH connection, including a fresh pinned host key. The
// server acknowledges every exec, but deliberately stalls the first two.
use russh::{
    keys::{Algorithm, PrivateKey, PublicKey, PublicKeyOrCertificate},
    server,
};
use std::sync::Arc;
use tokio::sync::{Semaphore, watch};

struct Pinned(PublicKey);

impl client::Handler for Pinned {
    type Error = russh::Error;
    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        Ok(matches!(key,PublicKeyOrCertificate::PublicKey{key,..} if key==&self.0))
    }
}

struct Service(tokio::sync::mpsc::Sender<()>);

impl server::Handler for Service {
    type Error = russh::Error;
    async fn auth_none(&mut self, user: &str) -> Result<server::Auth, Self::Error> {
        Ok(if user == "fixture" {
            server::Auth::Accept
        } else {
            server::Auth::reject()
        })
    }
    async fn channel_open_session(
        &mut self,
        _: russh::Channel<server::Msg>,
        reply: server::ChannelOpenHandle,
        _: &mut server::Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }
    async fn exec_request(
        &mut self,
        id: russh::ChannelId,
        cmd: &[u8],
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        assert_eq!(cmd, COMMAND.as_bytes());
        session.channel_success(id)?;
        if self.0.try_send(()).is_err() {
            session.data(id, WITHOUT_GPU.as_bytes().to_vec())?;
            session.exit_status_request(id, 0)?;
            session.eof(id)?;
            session.close(id)?;
        }
        Ok(())
    }
}

#[tokio::test]
async fn deadline_and_stop_release_the_channel_without_closing_ssh() {
    timeout(Duration::from_secs(5), async {
        let key = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap();
        let pinned = Pinned(key.public_key().clone());
        let (a, b) = tokio::io::duplex(65536);
        let (started, mut events) = tokio::sync::mpsc::channel(2);
        let server = tokio::spawn(async move {
            let mut config = server::Config::default();
            config.keys.push(key);
            let (_, connection) = server::start_stream(Arc::new(config), a, Service(started))
                .await
                .unwrap();
            let _ = connection.await;
        });
        let mut ssh = client::connect_stream(Arc::new(client::Config::default()), b, pinned)
            .await
            .unwrap();
        assert!(ssh.authenticate_none("fixture").await.unwrap().success());
        let permit = Arc::new(Semaphore::new(1));
        let (signal, stop) = watch::channel(());
        let open = || async {
            SessionChannel {
                channel: ssh.channel_open_session().await.unwrap(),
                stop: stop.clone(),
                permit: permit.clone().try_acquire_owned().unwrap(),
            }
        };
        let first = read_channel(open().await, Duration::from_millis(100)).await;
        assert_eq!(first.err(), Some(Fault::Timeout));
        events.recv().await.unwrap();
        let second = read_channel(open().await, Duration::from_secs(3));
        let trigger = async {
            events.recv().await.unwrap();
            signal.send(()).unwrap();
        };
        let (result, ()) = tokio::join!(second, trigger);
        assert_eq!(result.err(), Some(Fault::Unavailable));
        drop(events);
        let mut resumed = open().await;
        resumed.stop = signal.subscribe();
        let sample = read_channel(resumed, Duration::from_secs(2)).await.unwrap();
        assert_eq!(sample.cpu_total, Some(1000));
        assert_eq!(permit.available_permits(), 1);
        drop(ssh);
        server.await.unwrap();
    })
    .await
    .unwrap();
}
