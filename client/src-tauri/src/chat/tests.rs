use super::*;

fn local() -> Prepare {
    Prepare {
        request_id: Uuid::new_v4().to_string(),
        provider: Provider::Local,
        endpoint: String::new(),
        model: "local-model:1b".into(),
        prompt: "Explain the message".into(),
    }
}
fn approve(preview: Preview) -> Approval {
    Approval {
        request_id: preview.request_id,
        ticket: preview.ticket,
        manual: false,
    }
}

#[test]
fn only_the_previewed_bytes_can_be_delivered_once() {
    let now = Instant::now();
    let pool = Chats::default();
    let preview = pool.prepare(local(), now).unwrap();
    assert_eq!(preview.destination, "http://127.0.0.1:11434/api/chat");
    let forged = Approval {
        request_id: preview.request_id.clone(),
        ticket: Uuid::new_v4().to_string(),
        manual: false,
    };
    assert!(matches!(pool.begin(&forged, now), Err(Fault::Cancelled)));
    let prompt = preview.prompt.clone();
    let approved = approve(preview);
    let (payload, _) = pool.begin(&approved, now).unwrap();
    assert_eq!(&*payload.prompt, &prompt);
    assert!(matches!(pool.begin(&approved, now), Err(Fault::Cancelled)));
    pool.finish(&approved).unwrap();
    assert!(matches!(pool.begin(&approved, now), Err(Fault::Cancelled)));
    assert!(serde_json::from_value::<Approval>(serde_json::json!({"requestId":approved.request_id,"ticket":approved.ticket,"manual":false,"prompt":"replacement"})).is_err());
}
#[test]
fn permission_expires_and_cannot_be_carried_to_another_destination() {
    let pool = Chats::default();
    let now = Instant::now();
    let mut api = local();
    api.provider = Provider::Api;
    api.endpoint = "https://api.example.com/v1".into();
    let first = pool.prepare(api, now).unwrap();
    let second = pool.prepare(local(), now).unwrap();
    assert_eq!(
        first.destination,
        "https://api.example.com/v1/chat/completions"
    );
    let confused = Approval {
        request_id: first.request_id.clone(),
        ticket: second.ticket.clone(),
        manual: false,
    };
    assert!(matches!(pool.begin(&confused, now), Err(Fault::Cancelled)));
    assert!(matches!(
        pool.begin(&approve(first), now + EXPIRY),
        Err(Fault::Cancelled)
    ));
    pool.cancel(&second.request_id).unwrap();
    assert!(matches!(
        pool.begin(&approve(second), now),
        Err(Fault::Cancelled)
    ));
}

#[tokio::test]
async fn cancellation_and_reload_drop_pending_work_and_ignore_late_replies() {
    let pool = Chats::default();
    let now = Instant::now();
    let old = approve(pool.prepare(local(), now).unwrap());
    let (_, stop) = pool.begin(&old, now).unwrap();
    pool.cancel(&old.request_id).unwrap();
    assert!(stop.await.is_err());
    let next = approve(
        pool.prepare(
            Prepare {
                request_id: old.request_id.clone(),
                ..local()
            },
            now,
        )
        .unwrap(),
    );
    assert_eq!(pool.finish(&old), Err(Fault::Cancelled));
    let (_, stop) = pool.begin(&next, now).unwrap();
    pool.clear();
    assert!(stop.await.is_err());
    assert_eq!(pool.finish(&next), Err(Fault::Cancelled));
}
#[test]
fn pending_work_is_bounded_and_expired_previews_free_capacity() {
    let pool = Chats::default();
    let now = Instant::now();
    for _ in 0..LIMIT {
        pool.prepare(local(), now).unwrap();
    }
    assert!(matches!(pool.prepare(local(), now), Err(Fault::Busy)));
    assert!(pool.prepare(local(), now + EXPIRY).is_ok());
}
