use clew_core::dto::{
    ApiError, ApiErrorCode, ConsentStatus, GiveConsentRequest, HintEvent, HintLevel,
    HintProvenance, NextHintRequest, RecordProgressRequest,
};
use serde_json::{json, to_value};

#[test]
fn progress_accepts_a_global_id_and_a_tagged_hint_event() {
    let payload = json!({
        "exerciseId": "fr.prepa.pt.maths:exercise-1",
        "event": { "kind": "hintShown", "level": "l2", "provenance": "authored" }
    });
    let request: RecordProgressRequest = serde_json::from_value(payload.clone()).unwrap();

    assert_eq!(to_value(request).unwrap(), payload);
}

#[test]
fn consent_request_and_status_both_expose_the_inventory_version() {
    let request: GiveConsentRequest =
        serde_json::from_value(json!({ "inventoryVersion": 2 })).unwrap();
    assert_eq!(request.inventory_version, 2);
    assert!(serde_json::from_value::<GiveConsentRequest>(json!({})).is_err());

    let status = ConsentStatus {
        inventory_version: 3,
        granted: false,
    };
    assert_eq!(
        to_value(status).unwrap(),
        json!({ "inventoryVersion": 3, "granted": false }),
    );
}

#[test]
fn next_hint_requires_explicit_intent_and_preserves_a_language_override() {
    let payload = json!({
        "exerciseId": "fr.prepa.pt.maths:exercise-1",
        "mode": "ai",
        "replyLanguage": "en"
    });
    let request: NextHintRequest = serde_json::from_value(payload.clone()).unwrap();

    assert_eq!(to_value(request).unwrap(), payload);
    assert!(
        serde_json::from_value::<NextHintRequest>(json!({
            "exerciseId": "fr.prepa.pt.maths:exercise-1"
        }))
        .is_err()
    );
}

#[test]
fn hint_events_serialize_to_the_same_tagged_shape_on_both_transports() {
    let events = [
        HintEvent::Chunk {
            markdown: "Soit $x$.".into(),
            level: HintLevel::L1,
            provenance: HintProvenance::Ai,
        },
        HintEvent::End,
        HintEvent::Error {
            error: ApiError {
                code: ApiErrorCode::NetworkUnavailable,
            },
        },
        HintEvent::Cancelled,
    ];
    assert_eq!(
        to_value(events).unwrap(),
        json!([
            { "kind": "chunk", "markdown": "Soit $x$.", "level": "l1", "provenance": "ai" },
            { "kind": "end" },
            { "kind": "error", "error": { "code": "networkUnavailable" } },
            { "kind": "cancelled" }
        ]),
    );
}
