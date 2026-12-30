use clew_core::dto::{ConsentStatus, GiveConsentRequest, RecordProgressRequest};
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
