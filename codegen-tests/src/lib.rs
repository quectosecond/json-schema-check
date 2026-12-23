//! The generated modules (`build.rs`), compiled as a user's crate compiles
//! them, with every warning an error.
#![deny(warnings)]

pub mod report;

/// A generated module's `Validator`, by the module's path, as
/// `report::Generated`.
macro_rules! generated {
    ($($m:ident)::+) => {
        $crate::report::Generated {
            is_valid: |v| $($m)::+::Validator::new().is_valid(v),
            validate: |v| $($m)::+::Validator::new().validate(v),
            validate_with: |v, o| $($m)::+::Validator::new().validate_with(v, o),
        }
    };
}

pub mod order_schema {
    include!(concat!(env!("OUT_DIR"), "/order.rs"));
}
pub mod draft7_schema {
    include!(concat!(env!("OUT_DIR"), "/draft7.rs"));
}
pub mod draft2019_schema {
    include!(concat!(env!("OUT_DIR"), "/draft2019.rs"));
}
pub mod as7_schema {
    include!(concat!(env!("OUT_DIR"), "/as7.rs"));
}
pub mod meta_schema {
    include!(concat!(env!("OUT_DIR"), "/meta.rs"));
}
pub mod limits_schema {
    include!(concat!(env!("OUT_DIR"), "/limits.rs"));
}
pub mod marks_schema {
    include!(concat!(env!("OUT_DIR"), "/marks.rs"));
}
pub mod bare_schema {
    include!(concat!(env!("OUT_DIR"), "/bare.rs"));
}
/// A module for each group of the JSON-Schema-Test-Suite (`build.rs`).
pub mod suite {
    include!(concat!(env!("OUT_DIR"), "/suite.rs"));
}
/// The near-bound tests' modules (`build.rs`, `near_list.rs`).
pub mod near {
    include!(concat!(env!("OUT_DIR"), "/near.rs"));
}
/// The modules whose verdict the runtime may refuse at the depth bound
/// (`build.rs`, `apart_list.rs`).
pub mod apart {
    include!(concat!(env!("OUT_DIR"), "/apart.rs"));
}
/// The modules the golden output and the standard output are dumped through
/// (`build.rs`, `tests/reports.rs`).
pub mod reports {
    include!(concat!(env!("OUT_DIR"), "/reports.rs"));
}
/// The differential's modules (`build.rs`, `diff/`).
pub mod diff {
    include!(concat!(env!("OUT_DIR"), "/diff.rs"));
}
