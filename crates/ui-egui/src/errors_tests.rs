use framecraft_engine::{EngineError, bad};
use framecraft_i18n::{Lang, scoped};

use super::*;

#[test]
fn english_errors_read_as_the_engine_writes_them_with_labels() {
    scoped(Lang::En, || {
        assert_eq!(shown(&EngineError::NoDocument), "no open job");
        assert_eq!(shown(&bad("position.add", "`width` must be a number")), "New door/window: Width: must be a number");
        assert_eq!(message("step 2: `qty` must be a number"), "step 2: Quantity: must be a number");
    });
}

#[test]
fn italian_errors_translate_the_fixed_parts() {
    scoped(Lang::It, || {
        assert_eq!(shown(&EngineError::NoDocument), "nessuna commessa aperta");
        assert_eq!(shown(&bad("position.add", "`width` must be a number")), "Nuova porta/finestra: Larghezza: deve essere un numero");
        assert_eq!(message("something nobody translated"), "something nobody translated");
    });
}
