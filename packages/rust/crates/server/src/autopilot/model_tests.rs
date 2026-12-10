#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::File;
use crate::store::Checked;

fn evening() -> Value {
    json!({ "id": "program-1", "name": "Evening", "room": "room-1", "base": "base" })
}

#[test]
fn a_program_is_checked() {
    let program = |extra: Value| {
        let mut program = evening();
        if let (Some(fields), Some(extra)) = (program.as_object_mut(), extra.as_object()) {
            fields.extend(extra.clone());
        }
        let file = json!({ "version": "0.1.0", "programs": [program] });
        File::parse(&file.to_string())
    };
    assert!(program(json!({})).is_ok());
    assert!(program(json!({ "transition_ms": 9000 })).is_err());
    assert!(program(json!({ "schedules": [{ "days": [], "start": "10:00" }] })).is_err());
    assert!(program(json!({ "schedules": [{ "days": ["mon"], "start": "25:00" }] })).is_err());
    let basic = json!({ "kind": "basic", "scene": "a" });
    let random = |scene: &Value, duration: Value| json!({ "random": [{ "scene": scene, "min_s": 60, "max_s": 90, "duration_s": duration, "weight": 1 }] });
    assert!(program(random(&basic, json!(30))).is_ok());
    assert!(program(random(&basic, Value::Null)).is_err());
    assert!(
        program(random(
            &json!({ "kind": "stage", "scene": "storm" }),
            json!(30)
        ))
        .is_err()
    );
}
