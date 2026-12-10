use aureka_api::computation::routes;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn send(kind: &str, value: Value) -> (StatusCode, Value) {
    let response = routes()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/dev/compute/{kind}"))
                .header("content-type", "application/json")
                .body(Body::from(value.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    let status = response.status();
    let body = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}

#[tokio::test]
async fn seven_calculators_return_engine_outputs() {
    let cases = [
        ("sum", json!({"values":[1,2,3]}), "/result/sum", json!(6.0)),
        (
            "coverage",
            json!({"observed":1,"eligible":4}),
            "/result/percentage",
            json!(25.0),
        ),
        (
            "clinical-pathway",
            json!({"ppaServiceObservations":[{"status":"compliant"}]}),
            "/result/officialInmPpa/denominator",
            json!(1),
        ),
        (
            "incident-grading",
            json!({"A7":"Sentinel","D4":"","D7":""}),
            "/result/color",
            json!("merah"),
        ),
        (
            "realcost",
            json!({"episodes":[]}),
            "/result/component_total_mismatch_count",
            json!(0),
        ),
        (
            "logbook",
            json!({"year":2026,"records":[]}),
            "/result/total",
            json!(0),
        ),
        (
            "spm",
            json!({"indicator":{"source_mode":"manual","target_operator":">=","target_value":80,"calculation_config":{"method":"ratio","aggregation":"weighted_ratio","multiplier":100,"scale_max":4,"result_unit":"%"}},"months":[{"month":1,"input":{"numerator":1,"denominator":1}},{"month":2,"input":{"numerator":0,"denominator":9}}]}),
            "/result/aggregate/value",
            json!(10.0),
        ),
    ];
    for (kind, input, pointer, expected) in cases {
        let (status, body) = send(kind, input).await;
        assert_eq!(status, StatusCode::OK, "{kind}: {body}");
        assert_eq!(body["mode"], "synthetic_preview");
        assert_eq!(body.pointer(pointer), Some(&expected), "{kind}");
    }
}

#[tokio::test]
async fn rejects_extra_fields_invalid_values_and_oversized_requests() {
    for (kind, input) in [
        ("sum", json!({"values":[1],"patient_id":"synthetic"})),
        ("sum", json!({"values":[1e20]})),
        (
            "clinical-pathway",
            json!({"patientEpisodes":[{"eligibility":"eligible","compliance":"compliant","name":"synthetic"}]}),
        ),
        (
            "incident-grading",
            json!({"A7":"arbitrary notes","D4":"","D7":""}),
        ),
        ("logbook", json!({"year":2026,"room_id":30,"records":[]})),
        ("spm", json!({"indicator":{},"months":[]})),
    ] {
        assert_eq!(send(kind, input).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert_eq!(send("unknown", json!({})).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        send("sum", json!({"values":vec![1; 2049]})).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        send("sum", json!({"values":["x".repeat(600000)]})).await.0,
        StatusCode::PAYLOAD_TOO_LARGE
    );
}
