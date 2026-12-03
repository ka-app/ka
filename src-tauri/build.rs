fn main() {
    for key in [
        "COFFRE_TEST_LICENSE",
        "COFFRE_LOCAL_UPDATE_CA",
        "COFFRE_COMMERCIAL",
        "COFFRE_LICENSE_PUBKEY",
        "COFFRE_UPDATE_URL",
        "COFFRE_UPDATE_PUBKEY",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    if std::env::var("COFFRE_COMMERCIAL").as_deref() == Ok("1") {
        for key in [
            "COFFRE_LICENSE_PUBKEY",
            "COFFRE_UPDATE_URL",
            "COFFRE_UPDATE_PUBKEY",
        ] {
            assert!(
                !std::env::var(key).unwrap_or_default().trim().is_empty(),
                "Configuration commerciale absente : {key}"
            );
        }
    }
    tauri_build::build()
}
