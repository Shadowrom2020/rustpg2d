//! Tests that read `example_project` need it whole, and git keeps only a part of it (see `rustpg-checkout`). A crate with
//! such tests has this one as a dev-dependency: its build script fills the example, so cargo does it before any of the
//! crate's tests is built, and again when a file of it is missing or changed in the starter library. No test has to ask
//! for it, and none can forget to. (A crate of its own, so that a changed picture builds the tests again and not the
//! engine or the editor.)
