use mathml_motif_c::{
    common::{MMLStatus, MMLText, mml_text_free},
    node::{MMLNode, mml_node_free, mml_node_parse, mml_node_parse_latex},
};

#[test]
fn parser_availability_matches_features() {
    unsafe {
        for (parse, input, enabled) in [
            (
                mml_node_parse
                    as unsafe extern "C" fn(
                        *const u8,
                        usize,
                        *mut *mut MMLNode,
                        *mut *mut MMLText,
                    ) -> MMLStatus,
                b"<math><mi>x</mi></math>".as_slice(),
                cfg!(any(
                    feature = "rust-xml",
                    all(
                        feature = "native-xml",
                        any(target_vendor = "apple", target_os = "windows")
                    )
                )),
            ),
            (
                mml_node_parse_latex
                    as unsafe extern "C" fn(
                        *const u8,
                        usize,
                        *mut *mut MMLNode,
                        *mut *mut MMLText,
                    ) -> MMLStatus,
                b"x".as_slice(),
                cfg!(feature = "latex"),
            ),
        ] {
            let mut node: *mut MMLNode = std::ptr::null_mut();
            let mut detail: *mut MMLText = std::ptr::null_mut();
            let status = parse(input.as_ptr(), input.len(), &mut node, &mut detail);
            assert_eq!(
                status,
                if enabled {
                    MMLStatus::Ok
                } else {
                    MMLStatus::Unsupported
                }
            );
            assert_eq!(!node.is_null(), enabled);
            mml_node_free(node);
            mml_text_free(detail);
        }
    }
}
