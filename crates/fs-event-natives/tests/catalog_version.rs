//! The version of the module catalog is the version of the package.
//!
//! Pattern: Contract test – the package version (`[workspace.package] version`, equal to the tag) is the one source.
//! `catalog/commands.json` repeats it because the packager copies the file as it is and the host compares `at_least` of a
//! neighbour with it; this test is red as soon as the two differ.

use serde_json::Value;

#[test]
fn the_catalog_version_is_the_package_version() {
    let file: Value = serde_json::from_str(include_str!("../../../catalog/commands.json"))
        .expect("catalog/commands.json is not valid JSON");
    assert_eq!(
        file["version"].as_str(),
        Some(env!("CARGO_PKG_VERSION")),
        "catalog/commands.json `version` differs from the package version: raise both together"
    );
}

/// `contract_version` is the version of the module's own contract (x.y.z). It rises only when commands, forms or fields
/// change, not with the package. It stands in `catalog/commands.json` and nowhere else, so no value is repeated here.
#[test]
fn the_catalog_says_its_contract_version() {
    let file: Value = serde_json::from_str(include_str!("../../../catalog/commands.json"))
        .expect("catalog/commands.json is not valid JSON");
    let text = file["contract_version"]
        .as_str()
        .expect("catalog/commands.json: no text `contract_version`");
    let parts: Vec<&str> = text.split('.').collect();
    let number = |p: &&str| p.parse::<u64>().is_ok_and(|n| n.to_string() == *p);
    assert!(
        parts.len() == 3 && parts.iter().all(number),
        "catalog/commands.json `contract_version` is not x.y.z: {text}"
    );
}
