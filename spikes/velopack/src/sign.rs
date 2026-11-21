//! Spike signing tool (becomes `xtask release` later).
//!   spike-sign keygen <dir>
//!   spike-sign manifest <feed_dir> <channel> <secret_key_file> [version_override]

#[path = "manifest.rs"]
mod manifest;

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("keygen") => keygen(Path::new(&args[2])),
        Some("manifest") => write_manifest(Path::new(&args[2]), &args[3], Path::new(&args[4]), args.get(5)),
        _ => eprintln!("usage: spike-sign keygen <dir> | manifest <feed_dir> <channel> <sk> [version]"),
    }
}

fn keygen(dir: &Path) {
    let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("spike.pub"), kp.pk.to_box().unwrap().to_string()).unwrap();
    std::fs::write(dir.join("spike.key"), kp.sk.to_box(None).unwrap().to_string()).unwrap();
    println!("keys written to {}", dir.display());
}

/// Reads Velopack's releases.<channel>.json, keeps the newest full package, signs an Astra manifest for it.
fn write_manifest(feed: &Path, channel: &str, sk_path: &Path, version_override: Option<&String>) {
    let feed_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(feed.join(format!("releases.{channel}.json"))).unwrap()).unwrap();
    let newest = feed_json["Assets"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["Type"] == "Full")
        .max_by_key(|a| a["Version"].as_str().unwrap().parse::<semver::Version>().unwrap())
        .expect("no full package in feed");

    let m = manifest::Manifest {
        version: version_override.map_or(newest["Version"].as_str().unwrap(), |v| v.as_str()).parse().unwrap(),
        channel: channel.into(),
        artifacts: vec![manifest::Artifact {
            kind: "full".into(),
            file: newest["FileName"].as_str().unwrap().into(),
            sha256: newest["SHA256"].as_str().unwrap().into(),
            size: newest["Size"].as_u64().unwrap(),
        }],
    };
    let bytes = serde_json::to_vec_pretty(&m).unwrap();
    let sk = minisign::SecretKeyBox::from_string(&std::fs::read_to_string(sk_path).unwrap())
        .unwrap()
        .into_unencrypted_secret_key()
        .unwrap();
    let sig = minisign::sign(None, &sk, &bytes[..], None, None).unwrap();

    let out = feed.join(format!("astra-manifest.{channel}.json"));
    std::fs::write(&out, &bytes).unwrap();
    std::fs::write(out.with_extension("json.minisig"), sig.to_string()).unwrap();
    println!("signed manifest {} for {}", m.version, m.artifacts[0].file);
}
