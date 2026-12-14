use platform_win::{DIRTY_BIT, IDX_MASK, TripleBufferCore};

#[test]
fn constants_match_packed_layout() {
    assert_eq!(IDX_MASK, 0b11);
    assert_eq!(DIRTY_BIT, 0b100);
    assert_eq!(IDX_MASK & DIRTY_BIT, 0);
}

#[test]
fn initial_state_is_exclusive_permutation_and_clean() {
    let core = TripleBufferCore::new();
    // (write, shared, displaying, dirty)
    assert_eq!(core.snapshot(), (1, 2, 0, false));
    assert_eq!(core.write_index(), 1);
    assert_eq!(core.shared_index(), 2);
    assert_eq!(core.displaying_index(), 0);
    assert!(!core.is_dirty());
    assert!(core.is_consistent());

    let default_core = TripleBufferCore::default();
    assert_eq!(default_core.snapshot(), core.snapshot());
}

#[test]
fn acquire_on_clean_core_returns_none_and_changes_nothing() {
    let core = TripleBufferCore::new();
    for _ in 0..5 {
        assert_eq!(core.acquire_display(), None);
    }
    assert_eq!(core.snapshot(), (1, 2, 0, false));
}

#[test]
fn single_commit_then_acquire_then_reacquire_is_none() {
    let core = TripleBufferCore::new();
    assert_eq!(core.commit_write(), 1, "returns the slot just published");
    // Producer took over the previously shared slot (2); 1 is now shared+dirty.
    assert_eq!(core.snapshot(), (2, 1, 0, true));
    assert!(core.is_consistent());

    assert_eq!(core.acquire_display(), Some(1));
    // Old displaying slot 0 returned to the shared position, clean.
    assert_eq!(core.snapshot(), (2, 0, 1, false));
    assert!(core.is_consistent());

    assert_eq!(core.acquire_display(), None, "no new frame -> None");
    assert_eq!(core.snapshot(), (2, 0, 1, false));
}

#[test]
fn consecutive_commits_overwrite_unconsumed_frame_and_deliver_latest() {
    let core = TripleBufferCore::new();
    assert_eq!(core.commit_write(), 1);
    assert_eq!(core.snapshot(), (2, 1, 0, true));
    // Second commit before the consumer acquires: slot 1 is recycled to the producer.
    assert_eq!(core.commit_write(), 2);
    assert_eq!(core.snapshot(), (1, 2, 0, true));
    assert!(core.is_consistent());

    // Consumer sees only the latest frame (slot 2), never the overwritten slot 1.
    assert_eq!(core.acquire_display(), Some(2));
    assert_eq!(core.snapshot(), (1, 0, 2, false));
    assert_eq!(core.acquire_display(), None);

    // Producer keeps writing into 1, never into the displaying slot 2.
    assert_ne!(core.write_index(), core.displaying_index());
}

#[test]
fn write_slot_never_equals_displaying_or_shared_over_all_op_sequences() {
    // Exhaustive: every sequence of 10 ops (commit=0 / acquire=1) = 1024 sequences,
    // checked against a reference model of "latest unread published slot".
    for pattern in 0_u32..(1 << 10) {
        let core = TripleBufferCore::new();
        let mut model_latest_unread: Option<usize> = None;
        let mut model_displaying = 0_usize;
        for bit in 0..10 {
            if (pattern >> bit) & 1 == 0 {
                let w = core.write_index();
                assert_ne!(w, core.displaying_index());
                assert_eq!(core.commit_write(), w);
                model_latest_unread = Some(w);
            } else {
                let got = core.acquire_display();
                assert_eq!(got, model_latest_unread, "pattern={pattern:#b} bit={bit}");
                if let Some(idx) = got {
                    model_displaying = idx;
                    model_latest_unread = None;
                }
            }
            assert!(core.is_consistent(), "pattern={pattern:#b} bit={bit}");
            assert_eq!(core.displaying_index(), model_displaying);
            assert_ne!(core.write_index(), core.displaying_index());
            assert_eq!(core.is_dirty(), model_latest_unread.is_some());
        }
    }
}
