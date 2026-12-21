//! Regression for the idle leak: the hotswap poller asks the store for its
//! FFI roots every tick, and that used to parse every library's meta.json
//! into a fresh DataObject each time. ndata frees nothing until gc() runs,
//! so a host where nobody else collects (`newbound mcp` between tool calls)
//! grew without bound. A steady-state scan must allocate nothing on the
//! ndata heaps.
//!
//! `hotswap::rescan` is the public door to the same scan the poller runs.
//! No fixture library has a dylib, so nothing is ever loaded.
//!
//! One #[test] fn in its own binary on purpose: the heap counts are
//! process-wide, and gc() is never called between the two measurements -
//! an object allocated by a scan would still be on the heap and counted.

use flowlang::datastore::DataStore;
use flowlang::hotswap;

// ndata 0.3.17 exposes the object and bytes heaps; the array heap is
// crate-private. A parsed meta.json is always at least one object.
fn heap_sizes() -> (usize, usize) {
    (
        ndata::dataobject::oheap().lock().keys().len(),
        ndata::databytes::bheap().lock().keys().len(),
    )
}

#[test]
fn idle_scans_leave_the_ndata_heaps_alone() {
    let base = std::env::temp_dir().join(format!("nb_hotswap_idle_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let data = base.join("data");
    for i in 0..24 {
        let lib = data.join(format!("lib{}", i));
        std::fs::create_dir_all(&lib).unwrap();
        let meta = if i % 3 == 0 {
            format!(r#"{{"root":"idle_crate_{}","cargo":{{"ffi":true}}}}"#, i)
        } else {
            r#"{"root":"","desc":"static","cargo":{"dependencies":[]}}"#.to_string()
        };
        std::fs::write(lib.join("meta.json"), meta).unwrap();
    }
    DataStore::init(data.to_str().unwrap());

    // Warm-up: the first scan parses every meta.json once.
    hotswap::rescan();
    assert!(hotswap::loaded().is_empty());

    let before = heap_sizes();
    for _ in 0..500 {
        hotswap::rescan();
    }
    let after = heap_sizes();
    assert_eq!(
        before, after,
        "500 idle scans allocated on the ndata heaps (objects, bytes)"
    );

    // A changed meta.json is still noticed: one parse, one new object.
    std::fs::write(
        data.join("lib1").join("meta.json"),
        r#"{"root":"idle_crate_late","cargo":{"ffi":true}}"#,
    )
    .unwrap();
    hotswap::rescan();
    let changed = heap_sizes();
    assert!(changed.0 > after.0, "a changed meta.json was not re-read");

    let _ = std::fs::remove_dir_all(&base);
}
