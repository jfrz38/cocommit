use super::*;
use crate::commit::{DraftField, ValidationErrorKind};
use crate::{
    commit::{Capitalization, IssueStyle, MessagePolicy, TerminalPunctuation},
    settings::UiSections,
};

fn focus(app: &mut App, target: Focus) {
    while app.focus != target {
        assert_eq!(app.handle(AppEvent::Tab), AppAction::Continue);
    }
}

#[test]
fn repository_policy_restricts_types_suggests_scopes_and_formats_preview() {
    let mut policy = MessagePolicy {
        types: vec!["fix".to_owned()],
        types_are_restricted: true,
        scope_suggestions: vec!["api".to_owned()],
        ..MessagePolicy::default()
    };
    policy.subject.capitalization = Capitalization::Uppercase;
    policy.subject.terminal_punctuation = TerminalPunctuation::Require;
    policy.issue.prefix = "PROJ-".to_owned();
    policy.issue.style = IssueStyle::Plain;
    let mut app = App::new(false).with_message_policy(&policy);

    assert_eq!(app.form.commit_type.to_string(), "fix");
    app.open_picker();
    let Mode::TypePicker(picker) = &app.mode else {
        panic!("type picker should open");
    };
    assert_eq!(
        app.type_choices(picker),
        vec![TypeChoice::Standard("fix".to_owned())]
    );

    app.mode = Mode::Form;
    app.focus = Focus::Scope;
    app.handle(AppEvent::Enter);
    assert!(matches!(app.mode, Mode::ScopePicker(_)));
    app.handle(AppEvent::Enter);
    assert_eq!(app.form.scope.to_string(), "api");

    app.form.message = Input::new("Add endpoint.".to_owned());
    app.form.issue = Input::new("42".to_owned());
    assert_eq!(app.preview(), "fix(api): Add endpoint. PROJ-42");
}

#[test]
fn tab_cycles_through_all_focus_targets() {
    let mut app = App::new(false);
    let expected = [
        Focus::Scope,
        Focus::Breaking,
        Focus::Message,
        Focus::Body,
        Focus::Footers,
        Focus::Issue,
        Focus::Sign,
        Focus::StagedChanges,
        Focus::Preview,
        Focus::Submit,
        Focus::CommitType,
    ];

    for target in expected {
        app.handle(AppEvent::Tab);
        assert_eq!(app.focus, target);
    }
}

#[test]
fn back_tab_cycles_in_reverse() {
    let mut app = App::new(false);
    let expected = [
        Focus::Submit,
        Focus::Preview,
        Focus::StagedChanges,
        Focus::Sign,
        Focus::Issue,
        Focus::Footers,
        Focus::Body,
        Focus::Message,
        Focus::Breaking,
        Focus::Scope,
        Focus::CommitType,
    ];

    for target in expected {
        app.handle(AppEvent::BackTab);
        assert_eq!(app.focus, target);
    }
}

#[test]
fn every_section_combination_has_a_complete_focus_path() {
    for flags in 0..16 {
        let sections = UiSections {
            staged_changes: flags & 1 != 0,
            body: flags & 2 != 0,
            footers: flags & 4 != 0,
            issue: flags & 8 != 0,
            ..UiSections::default()
        };
        let mut app = App::new(false).with_sections(sections);
        let expected = app.visible_focuses();

        for target in expected
            .iter()
            .copied()
            .cycle()
            .skip(1)
            .take(expected.len())
        {
            app.handle(AppEvent::Tab);
            assert_eq!(app.focus, target, "failed configuration {flags:04b}");
        }
        assert_eq!(
            app.focus,
            Focus::CommitType,
            "failed configuration {flags:04b}"
        );
    }
}

#[test]
fn hidden_optional_sections_are_absent_from_draft_and_interaction() {
    let sections = UiSections {
        staged_changes: true,
        body: false,
        footers: false,
        issue: false,
        ..UiSections::default()
    };
    let mut app = App::new(false).with_sections(sections);
    app.form.body = Input::new("must not render".to_owned());
    app.form.issue = Input::new("42".to_owned());
    app.form.footers = vec![Footer::new("Closes".to_owned(), "#42".to_owned())];
    app = app.with_sections(sections);

    assert_eq!(
        app.visible_focuses(),
        vec![
            Focus::CommitType,
            Focus::Scope,
            Focus::Breaking,
            Focus::Message,
            Focus::Sign,
            Focus::StagedChanges,
            Focus::Preview,
            Focus::Submit,
        ]
    );
    assert_eq!(app.preview(), "feat: ");
    assert!(app.form.body.to_string().is_empty());
    assert!(app.form.issue.to_string().is_empty());
    assert!(app.form.footers.is_empty());
}

#[test]
fn hidden_header_fields_produce_a_subject_only_and_hidden_sign_is_retained() {
    let sections = UiSections {
        commit_type: false,
        scope: true,
        breaking: true,
        sign: false,
        ..UiSections::default()
    };
    let policy = MessagePolicy {
        types: vec!["fix".to_owned()],
        types_are_restricted: true,
        ..MessagePolicy::default()
    };
    let mut app = App::new(true)
        .with_sections(sections)
        .with_message_policy(&policy);
    app.form.scope = Input::new("ignored".to_owned());
    app.form.breaking = true;
    app.form.message = Input::new("plain subject".to_owned());

    assert_eq!(app.focus, Focus::Message);
    assert_eq!(app.preview(), "plain subject");
    assert_eq!(app.form.commit_type.to_string(), "");
    assert!(!app.visible_focuses().contains(&Focus::CommitType));
    assert!(!app.visible_focuses().contains(&Focus::Scope));
    assert!(!app.visible_focuses().contains(&Focus::Breaking));
    assert!(!app.visible_focuses().contains(&Focus::Sign));

    let AppAction::Submit(intent) = app.handle(AppEvent::Submit) else {
        panic!("subject-only draft should submit");
    };
    assert_eq!(intent.draft.commit_type, None);
    assert_eq!(intent.draft.scope, None);
    assert!(!intent.draft.breaking);
    assert!(intent.sign);
}

#[test]
fn resolved_defaults_prefill_only_visible_fields() {
    let defaults = ComposerDefaults {
        commit_type: Some("fix".to_owned()),
        scope: Some("api".to_owned()),
        body: Some("context".to_owned()),
        issue: Some("42".to_owned()),
    };
    let app = App::new(false)
        .with_sections(UiSections {
            body: false,
            ..UiSections::default()
        })
        .with_defaults(&defaults);

    assert_eq!(app.form.commit_type.to_string(), "fix");
    assert_eq!(app.form.scope.to_string(), "api");
    assert!(app.form.body.to_string().is_empty());
    assert_eq!(app.form.issue.to_string(), "42");
}

#[test]
fn hidden_staged_changes_keep_all_files_committable_without_exclusions() {
    let mut app = App::new(false).with_sections(UiSections {
        staged_changes: false,
        ..UiSections::default()
    });
    app.set_staged_changes(crate::git::StagedChanges {
        files: vec![
            crate::git::StagedFile::from_display_paths(
                crate::git::StagedChangeKind::Added,
                "one.txt",
                None,
            ),
            crate::git::StagedFile::from_display_paths(
                crate::git::StagedChangeKind::Modified,
                "two.txt",
                None,
            ),
        ],
        ..Default::default()
    });

    assert!(!app.visible_focuses().contains(&Focus::StagedChanges));
    assert_eq!(app.included_staged_count(), 2);
    assert!(app.excluded_staged_files().is_empty());
    assert!(!app.staged_file_is_included(0));
}

#[test]
fn reapplying_staged_section_settings_updates_selection_visibility() {
    let mut app = App::new(false);
    app.set_staged_changes(crate::git::StagedChanges {
        files: vec![
            crate::git::StagedFile::from_display_paths(
                crate::git::StagedChangeKind::Added,
                "one.txt",
                None,
            ),
            crate::git::StagedFile::from_display_paths(
                crate::git::StagedChangeKind::Modified,
                "two.txt",
                None,
            ),
        ],
        ..Default::default()
    });

    app = app.with_sections(UiSections {
        staged_changes: false,
        ..UiSections::default()
    });
    assert_eq!(app.included_staged_count(), 2);
    assert!(app.excluded_staged_files().is_empty());

    app = app.with_sections(UiSections::default());
    assert_eq!(app.included_staged_count(), 2);
    assert!(app.staged_file_is_included(0));
    assert!(app.staged_file_is_included(1));
}

#[test]
fn staged_changes_select_files_and_leave_the_list_at_its_boundaries() {
    let mut app = App::new(false);
    app.set_staged_changes(crate::git::StagedChanges {
        files: vec![
            crate::git::StagedFile::from_display_paths(
                crate::git::StagedChangeKind::Added,
                "one.txt",
                None,
            ),
            crate::git::StagedFile::from_display_paths(
                crate::git::StagedChangeKind::Modified,
                "two.txt",
                None,
            ),
        ],
        ..Default::default()
    });
    focus(&mut app, Focus::StagedChanges);

    app.handle(AppEvent::Down);
    assert_eq!(app.focus, Focus::StagedChanges);
    assert_eq!(app.staged_selected(), 1);
    app.handle(AppEvent::Down);
    assert_eq!(app.focus, Focus::Preview);
    app.handle(AppEvent::Tab);
    assert_eq!(app.focus, Focus::Submit);
    app.handle(AppEvent::BackTab);
    assert_eq!(app.focus, Focus::Preview);
    app.handle(AppEvent::BackTab);
    assert_eq!(app.focus, Focus::StagedChanges);
    app.handle(AppEvent::Edit(Edit::Home));
    assert_eq!(app.staged_selected(), 0);
    app.handle(AppEvent::Up);
    assert_eq!(app.focus, Focus::Sign);
    app.handle(AppEvent::Down);
    assert_eq!(app.focus, Focus::StagedChanges);
    app.handle(AppEvent::Edit(Edit::Home));
    assert_eq!(app.staged_selected(), 0);
    app.handle(AppEvent::Edit(Edit::End));
    assert_eq!(app.staged_selected(), 1);
}

#[test]
fn space_only_toggles_boolean_controls() {
    let mut app = App::new(false);
    app.handle(AppEvent::Space);
    assert!(!app.form.breaking);
    assert!(!app.sign);

    focus(&mut app, Focus::Breaking);
    app.handle(AppEvent::Space);
    assert!(app.form.breaking);

    focus(&mut app, Focus::Sign);
    app.handle(AppEvent::Space);
    assert!(app.sign);
}

#[test]
fn space_on_an_empty_staged_list_is_a_noop() {
    let mut app = App::new(false);
    focus(&mut app, Focus::StagedChanges);

    assert_eq!(app.handle(AppEvent::Space), AppAction::Continue);
    assert!(app.excluded_staged_files().is_empty());
}

#[test]
fn space_excludes_the_selected_file_but_keeps_one_file_included() {
    let mut app = App::new(false);
    app.set_staged_changes(crate::git::StagedChanges {
        files: vec![
            crate::git::StagedFile::from_display_paths(
                crate::git::StagedChangeKind::Added,
                "one.txt",
                None,
            ),
            crate::git::StagedFile::from_display_paths(
                crate::git::StagedChangeKind::Modified,
                "two.txt",
                None,
            ),
        ],
        ..Default::default()
    });
    focus(&mut app, Focus::StagedChanges);
    app.handle(AppEvent::Down);

    assert_eq!(app.handle(AppEvent::Space), AppAction::Continue);
    assert_eq!(app.included_staged_count(), 1);
    assert_eq!(
        app.excluded_staged_files(),
        vec![crate::git::StagedFile::from_display_paths(
            crate::git::StagedChangeKind::Modified,
            "two.txt",
            None,
        )]
    );

    app.handle(AppEvent::Up);
    assert_eq!(app.handle(AppEvent::Space), AppAction::Continue);
    assert_eq!(
        app.feedback.operation_status.as_deref(),
        Some("Cannot unstage the last staged file")
    );
}

#[test]
fn typing_on_type_opens_the_picker_with_the_typed_query() {
    let mut app = App::new(false);
    app.handle(AppEvent::Edit(Edit::Insert('d')));
    let Mode::TypePicker(picker) = &app.mode else {
        panic!("type picker should be open");
    };
    assert_eq!(picker.query.to_string(), "d");
    assert_eq!(picker.choices()[0], TypeChoice::Standard("docs".to_owned()));

    app.handle(AppEvent::Enter);
    assert_eq!(app.form.commit_type.to_string(), "docs");

    focus(&mut app, Focus::Scope);
    app.handle(AppEvent::Edit(Edit::Insert('a')));
    assert_eq!(app.form.scope.to_string(), "a");

    focus(&mut app, Focus::Message);
    app.handle(AppEvent::Edit(Edit::Insert('b')));
    app.handle(AppEvent::Space);
    app.handle(AppEvent::Edit(Edit::Insert('c')));
    assert_eq!(app.form.message.to_string(), "b c");
}

#[test]
fn enter_opens_picker_and_selects_standard_type() {
    let mut app = App::new(false);
    app.handle(AppEvent::Enter);
    assert!(matches!(app.mode, Mode::TypePicker(_)));

    app.handle(AppEvent::Edit(Edit::Insert('f')));
    app.handle(AppEvent::Edit(Edit::Insert('i')));
    app.handle(AppEvent::Edit(Edit::Insert('x')));
    assert_eq!(app.handle(AppEvent::Enter), AppAction::Continue);
    assert!(matches!(app.mode, Mode::Form));
    assert_eq!(app.form.commit_type.to_string(), "fix");
    assert_eq!(app.focus, Focus::Scope);
}

#[test]
fn picker_uses_case_insensitive_prefix_filtering() {
    let mut picker = TypePickerState {
        query: Input::new("DO".to_owned()),
        highlighted: 0,
    };
    assert_eq!(
        picker.choices(),
        vec![
            TypeChoice::Standard("docs".to_owned()),
            TypeChoice::CustomQuery("DO".to_owned())
        ]
    );

    picker.query = Input::new("feat".to_owned());
    assert_eq!(
        picker.choices(),
        vec![TypeChoice::Standard("feat".to_owned())]
    );
}

#[test]
fn picker_custom_query_is_selected() {
    let mut app = App::new(false);
    app.handle(AppEvent::Enter);
    for character in "deploy".chars() {
        app.handle(AppEvent::Edit(Edit::Insert(character)));
    }
    app.handle(AppEvent::Enter);

    assert_eq!(app.form.commit_type.to_string(), "deploy");
    assert_eq!(app.focus, Focus::Scope);
}

#[test]
fn picker_accepts_a_query_without_a_matching_prefix() {
    let mut app = App::new(false);
    app.handle(AppEvent::Edit(Edit::Insert('d')));
    app.handle(AppEvent::Edit(Edit::Insert('o')));
    app.handle(AppEvent::Edit(Edit::Insert('s')));
    app.handle(AppEvent::Enter);

    assert_eq!(app.form.commit_type.to_string(), "dos");
    assert_eq!(app.focus, Focus::Scope);
}

#[test]
fn picker_escape_keeps_existing_type_and_tabs_do_nothing() {
    let mut app = App::new(false);
    app.handle(AppEvent::Enter);
    app.handle(AppEvent::Tab);
    app.handle(AppEvent::BackTab);
    app.handle(AppEvent::Escape);

    assert!(matches!(app.mode, Mode::Form));
    assert_eq!(app.form.commit_type.to_string(), "feat");
    assert_eq!(app.focus, Focus::CommitType);
}

#[test]
fn cancelling_a_type_search_keeps_existing_validation_feedback() {
    let mut app = App::new(false);
    app.feedback.validation_error = Some(ValidationError {
        field: DraftField::Message,
        kind: ValidationErrorKind::Required,
    });

    app.handle(AppEvent::Edit(Edit::Insert('d')));
    app.handle(AppEvent::Escape);

    assert_eq!(
        app.feedback.validation_error,
        Some(ValidationError {
            field: DraftField::Message,
            kind: ValidationErrorKind::Required,
        })
    );
}

#[test]
fn picker_navigation_wraps() {
    let mut app = App::new(false);
    app.handle(AppEvent::Enter);
    app.handle(AppEvent::Up);
    let Mode::TypePicker(picker) = &app.mode else {
        panic!("type picker should be open");
    };
    assert_eq!(picker.highlighted, picker.choices().len() - 1);
}

#[test]
fn paste_sanitizes_line_breaks_in_form_and_picker() {
    let mut app = App::new(false);
    focus(&mut app, Focus::Message);
    app.handle(AppEvent::Paste("add\r\nnew\nfeature".to_owned()));
    assert_eq!(app.form.message.to_string(), "add new feature");

    focus(&mut app, Focus::CommitType);
    app.handle(AppEvent::Enter);
    app.handle(AppEvent::Paste("custom\r\ntype".to_owned()));
    let Mode::TypePicker(picker) = &app.mode else {
        panic!("type picker should be open");
    };
    assert_eq!(picker.query.to_string(), "custom type");
}

#[test]
fn scope_picker_rejects_invalid_pastes_without_partial_insertion() {
    let mut app = App::new(false);
    app.open_scope_picker();

    app.handle(AppEvent::Paste("valid(scope)".to_owned()));

    let Mode::ScopePicker(picker) = &app.mode else {
        panic!("scope picker should remain open");
    };
    assert!(picker.query.to_string().is_empty());
    assert_eq!(
        app.feedback.input_error,
        Some(InputError::InvalidScopeCharacter)
    );
}

#[test]
fn empty_paste_preserves_picker_input_errors() {
    let mut app = App::new(false);
    app.open_picker();
    app.feedback.input_error = Some(InputError::FieldTooLong);
    app.handle(AppEvent::Paste(String::new()));
    assert_eq!(app.feedback.input_error, Some(InputError::FieldTooLong));

    app.open_scope_picker();
    app.feedback.input_error = Some(InputError::FieldTooLong);
    app.handle(AppEvent::Paste(String::new()));
    assert_eq!(app.feedback.input_error, Some(InputError::FieldTooLong));

    app.open_footer_name_picker();
    app.feedback.input_error = Some(InputError::FieldTooLong);
    app.handle(AppEvent::Paste(String::new()));
    assert_eq!(app.feedback.input_error, Some(InputError::FieldTooLong));
}

#[test]
fn input_rejects_control_characters_without_changing_the_field() {
    let mut app = App::new(false);
    focus(&mut app, Focus::Message);

    app.handle(AppEvent::Edit(Edit::Insert('\u{1b}')));

    assert!(app.form.message.to_string().is_empty());
    assert_eq!(app.feedback.input_error, Some(InputError::ControlCharacter));
    app.handle(AppEvent::Paste("valid\0paste".to_owned()));
    assert!(app.form.message.to_string().is_empty());
    assert_eq!(
        app.feedback.input_error,
        Some(InputError::PasteUnsupportedContent)
    );

    focus(&mut app, Focus::Footers);
    app.handle(AppEvent::Edit(Edit::Insert('a')));
    app.handle(AppEvent::Enter);
    {
        let Mode::FooterEditor(editor) = &mut app.mode else {
            panic!("footer editor should open");
        };
        editor.focus = FooterEditorFocus::Value;
        editor.value = Input::new("a".repeat(MAX_FOOTER_VALUE_LENGTH - 1));
    }
    app.handle(AppEvent::Paste("bc".to_owned()));
    let Mode::FooterEditor(editor) = &app.mode else {
        panic!("footer editor should remain open");
    };
    assert_eq!(
        editor.value.to_string().chars().count(),
        MAX_FOOTER_VALUE_LENGTH - 1
    );
    assert_eq!(
        app.feedback.input_error,
        Some(InputError::PasteExceedsFieldLimit)
    );
}

#[test]
fn validation_feedback_takes_priority_over_operation_feedback() {
    let mut app = App::new(false);
    app.feedback.validation_error = Some(ValidationError {
        field: DraftField::Message,
        kind: ValidationErrorKind::Required,
    });
    app.set_operation_error("Cannot unstage the last staged file");

    assert!(app.feedback.validation_error.is_some());
    assert!(app.feedback.operation_status.is_some());
}

#[test]
fn picker_clears_rejected_input_feedback_when_cancelled() {
    let mut app = App::new(false);
    app.feedback.validation_error = Some(ValidationError {
        field: DraftField::Message,
        kind: ValidationErrorKind::Required,
    });
    focus(&mut app, Focus::CommitType);
    app.handle(AppEvent::Edit(Edit::Insert('\u{1b}')));
    assert_eq!(app.feedback.input_error, Some(InputError::ControlCharacter));

    app.handle(AppEvent::Escape);

    assert!(app.feedback.input_error.is_none());
    assert!(app.feedback.validation_error.is_some());
}

#[test]
fn input_enforces_field_and_paste_limits_without_partial_insertion() {
    let mut app = App::new(false);
    focus(&mut app, Focus::Issue);
    app.handle(AppEvent::Paste("9".repeat(MAX_ISSUE_LENGTH)));
    assert_eq!(app.form.issue.to_string(), "9".repeat(MAX_ISSUE_LENGTH));

    app.handle(AppEvent::Edit(Edit::Insert('9')));
    assert_eq!(app.form.issue.to_string(), "9".repeat(MAX_ISSUE_LENGTH));
    assert_eq!(app.feedback.input_error, Some(InputError::FieldTooLong));

    focus(&mut app, Focus::Message);
    app.handle(AppEvent::Paste("a".repeat(MAX_MESSAGE_LENGTH + 1)));
    assert!(app.form.message.to_string().is_empty());
    assert_eq!(
        app.feedback.input_error,
        Some(InputError::PasteExceedsFieldLimit)
    );

    app.handle(AppEvent::Paste("b".repeat(MAX_PASTE_LENGTH + 1)));
    assert!(app.form.message.to_string().is_empty());
    assert_eq!(
        app.feedback.input_error,
        Some(InputError::PasteUnsupportedContent)
    );
}

#[test]
fn unicode_input_counts_characters_instead_of_bytes() {
    let mut app = App::new(false);
    focus(&mut app, Focus::Scope);
    app.handle(AppEvent::Paste("界".repeat(MAX_SCOPE_LENGTH)));

    assert_eq!(app.form.scope.to_string().chars().count(), MAX_SCOPE_LENGTH);
    app.handle(AppEvent::Edit(Edit::Insert('界')));
    assert_eq!(app.form.scope.to_string().chars().count(), MAX_SCOPE_LENGTH);
    assert_eq!(app.feedback.input_error, Some(InputError::FieldTooLong));
}

#[test]
fn cursor_moves_by_character_and_word_in_text_fields() {
    let mut app = App::new(false);
    focus(&mut app, Focus::Message);
    app.form.message = Input::new("one two".to_owned());

    app.handle(AppEvent::Edit(Edit::PreviousChar));
    assert_eq!(app.form.message.cursor(), 6);
    app.handle(AppEvent::Edit(Edit::PreviousWord));
    assert_eq!(app.form.message.cursor(), 4);
    app.handle(AppEvent::Edit(Edit::NextChar));
    assert_eq!(app.form.message.cursor(), 5);
    app.handle(AppEvent::Edit(Edit::NextWord));
    assert_eq!(app.form.message.cursor(), 7);
}

#[test]
fn word_deletion_removes_text_before_and_after_the_cursor() {
    let mut app = App::new(false);
    focus(&mut app, Focus::Message);
    app.form.message = Input::new("one two three".to_owned());

    app.handle(AppEvent::Edit(Edit::DeletePreviousWord));
    assert_eq!(app.form.message.to_string(), "one two ");
    assert_eq!(app.form.message.cursor(), 8);

    app.handle(AppEvent::Edit(Edit::Home));
    app.handle(AppEvent::Edit(Edit::DeleteNextWord));
    assert_eq!(app.form.message.to_string(), "two ");
    assert_eq!(app.form.message.cursor(), 0);
}

#[test]
fn line_deletion_preserves_text_on_the_other_side_of_the_cursor() {
    for (edit, expected, cursor) in [
        (Edit::DeleteToLineStart, "el login", 0),
        (Edit::DeleteToLineEnd, "corrige ", 8),
    ] {
        let mut app = App::new(false);
        focus(&mut app, Focus::Message);
        app.form.message = Input::new("corrige el login".to_owned()).with_cursor(8);

        app.handle(AppEvent::Edit(edit));

        assert_eq!(app.form.message.value(), expected);
        assert_eq!(app.form.message.cursor(), cursor);
    }
}

#[test]
fn line_deletion_handles_empty_fields_and_cursor_boundaries() {
    for (value, cursor, edit, expected, expected_cursor) in [
        ("", 0, Edit::DeleteToLineStart, "", 0),
        ("", 0, Edit::DeleteToLineEnd, "", 0),
        ("login", 0, Edit::DeleteToLineStart, "login", 0),
        ("login", 5, Edit::DeleteToLineEnd, "login", 5),
        ("login", 5, Edit::DeleteToLineStart, "", 0),
        ("login", 0, Edit::DeleteToLineEnd, "", 0),
        ("á界e\u{301}🙂", 5, Edit::DeleteToLineStart, "", 0),
        ("á界e\u{301}🙂", 0, Edit::DeleteToLineEnd, "", 0),
    ] {
        let mut app = App::new(false);
        focus(&mut app, Focus::Message);
        app.form.message = Input::new(value.to_owned()).with_cursor(cursor);

        app.handle(AppEvent::Edit(edit));

        assert_eq!(app.form.message.value(), expected);
        assert_eq!(app.form.message.cursor(), expected_cursor);
    }
}

#[test]
fn line_deletion_preserves_other_logical_lines_and_unicode_graphemes() {
    for (edit, expected, cursor) in [
        (
            Edit::DeleteToLineStart,
            "first\n界e\u{301}🙂 suffix\nlast",
            6,
        ),
        (Edit::DeleteToLineEnd, "first\ná prefix \nlast", 15),
    ] {
        let mut app = App::new(false);
        focus(&mut app, Focus::Body);
        app.form.body =
            Input::new("first\ná prefix 界e\u{301}🙂 suffix\nlast".to_owned()).with_cursor(15);

        app.handle(AppEvent::Edit(edit));

        assert_eq!(app.form.body.value(), expected);
        assert_eq!(app.form.body.cursor(), cursor);
    }
}

#[test]
fn line_deletion_does_not_cross_an_adjacent_newline() {
    for (cursor, edit) in [
        (4, Edit::DeleteToLineEnd),
        (5, Edit::DeleteToLineStart),
        (5, Edit::DeleteToLineEnd),
        (6, Edit::DeleteToLineStart),
    ] {
        let mut input = Input::new("line\n\nlast".to_owned()).with_cursor(cursor);
        edit.apply(&mut input);
        assert_eq!(input.value(), "line\n\nlast");
        assert_eq!(input.cursor(), cursor);
    }
}

#[test]
fn line_deletion_only_changes_the_focused_text_input() {
    let mut app = App::new(false);
    app.form.message = Input::new("keep message".to_owned());
    app.form.body = Input::new("keep body".to_owned());
    for target in [Focus::Breaking, Focus::Footers, Focus::Sign, Focus::Submit] {
        focus(&mut app, target);
        app.handle(AppEvent::Edit(Edit::DeleteToLineStart));
        app.handle(AppEvent::Edit(Edit::DeleteToLineEnd));
        assert_eq!(app.form.message.value(), "keep message");
        assert_eq!(app.form.body.value(), "keep body");
    }

    let footer = crate::commit::Footer::new(
        "Reviewed-by".to_owned(),
        "first\ná界e\u{301}🙂\nlast".to_owned(),
    );
    let mut editor = FooterEditorState::new(None, Some(&footer));
    editor.focus = FooterEditorFocus::Value;
    editor.value = editor.value.with_cursor(11);
    editor.edit(Edit::DeleteToLineStart).unwrap();
    assert_eq!(editor.value.value(), "first\n\nlast");
    assert_eq!(editor.token.value(), "Reviewed-by");
}

#[test]
fn editing_shortcuts_move_and_clear_the_message_from_terminal_events() {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

    let mut app = App::new(false);
    focus(&mut app, Focus::Message);
    app.form.message = Input::new("corrige el login".to_owned()).with_cursor(8);
    for (character, cursor, value) in [
        ('a', 0, "corrige el login"),
        ('e', 16, "corrige el login"),
        ('u', 0, ""),
    ] {
        let event = crate::event::map(Event::Key(KeyEvent::new(
            KeyCode::Char(character),
            KeyModifiers::CONTROL,
        )))
        .unwrap();
        app.handle(event);
        assert_eq!(app.form.message.value(), value);
        assert_eq!(app.form.message.cursor(), cursor);
    }
}

#[test]
fn word_operations_share_boundaries_for_punctuation_and_unicode() {
    for (value, start, end) in [
        ("fix-login", 0, 4),
        ("src/login", 0, 4),
        ("user_name next", 0, 10),
        ("área  próxima", 0, 6),
        ("界 🙂 login", 4, 9),
    ] {
        let mut moved = Input::new(value.to_owned()).with_cursor(start);
        Edit::NextWord.apply(&mut moved);
        assert_eq!(moved.cursor(), end, "{value}");

        let mut deleted = Input::new(value.to_owned()).with_cursor(start);
        Edit::DeleteNextWord.apply(&mut deleted);
        let expected: String = value
            .chars()
            .take(start)
            .chain(value.chars().skip(end))
            .collect();
        assert_eq!(deleted.value(), expected, "{value}");
        assert_eq!(deleted.cursor(), start);
    }
}

#[test]
fn cancel_actions_cancel_from_both_modes() {
    let mut app = App::new(false);
    assert_eq!(app.handle(AppEvent::Escape), AppAction::Cancel);
    app.handle(AppEvent::Enter);
    assert_eq!(app.handle(AppEvent::Cancel), AppAction::Cancel);
}

#[test]
fn invalid_submission_focuses_the_first_invalid_field() {
    let mut app = App::new(false);
    app.form.commit_type = Input::default();
    focus(&mut app, Focus::Submit);

    assert_eq!(app.handle(AppEvent::Enter), AppAction::Continue);
    assert_eq!(app.focus, Focus::CommitType);
    assert_eq!(
        app.feedback.validation_error,
        Some(ValidationError {
            field: DraftField::CommitType,
            kind: ValidationErrorKind::Required
        })
    );
}

#[test]
fn valid_submission_preserves_signing_choice_and_clears_errors_on_edit() {
    let mut app = App::new(true);
    focus(&mut app, Focus::Submit);
    assert_eq!(app.handle(AppEvent::Enter), AppAction::Continue);
    assert!(app.feedback.validation_error.is_some());

    focus(&mut app, Focus::Message);
    app.handle(AppEvent::Edit(Edit::Insert('a')));
    assert!(app.feedback.validation_error.is_none());
    focus(&mut app, Focus::Submit);
    let AppAction::Submit(intent) = app.handle(AppEvent::Enter) else {
        panic!("valid form should submit");
    };
    assert_eq!(intent.draft.message, "a");
    assert!(intent.sign);
    assert!(intent.excluded_files.is_empty());
}

#[test]
fn arrow_keys_cycle_through_form_focus_targets() {
    let mut app = App::new(false);
    assert_eq!(app.handle(AppEvent::Down), AppAction::Continue);
    assert_eq!(app.focus, Focus::Scope);
    assert_eq!(app.handle(AppEvent::Up), AppAction::Continue);
    assert_eq!(app.focus, Focus::CommitType);
    assert_eq!(app.handle(AppEvent::Up), AppAction::Continue);
    assert_eq!(app.focus, Focus::Submit);
}

#[test]
fn help_toggles_without_losing_the_previous_mode() {
    let mut app = App::new(false);
    app.focus = Focus::Message;
    app.handle(AppEvent::Help);
    assert!(matches!(app.mode, Mode::Help(_)));
    app.handle(AppEvent::Escape);
    assert!(matches!(app.mode, Mode::Form));
    assert_eq!(app.focus, Focus::Message);

    app.focus = Focus::CommitType;
    app.handle(AppEvent::Enter);
    app.handle(AppEvent::Help);
    app.handle(AppEvent::Help);
    assert!(matches!(app.mode, Mode::TypePicker(_)));
}

#[test]
fn submit_event_submits_from_any_form_field_but_not_the_picker() {
    let mut app = App::new(true);
    app.form.message = Input::new("add endpoint".to_owned());
    assert!(matches!(app.handle(AppEvent::Submit), AppAction::Submit(_)));

    app.handle(AppEvent::Enter);
    assert!(matches!(app.mode, Mode::TypePicker(_)));
    assert_eq!(app.handle(AppEvent::Submit), AppAction::Continue);
    assert!(matches!(app.mode, Mode::TypePicker(_)));
}

#[test]
fn submission_intent_includes_excluded_staged_files() {
    let mut app = App::new(false);
    app.form.message = Input::new("add endpoint".to_owned());
    app.set_staged_changes(crate::git::StagedChanges {
        files: vec![
            crate::git::StagedFile::from_display_paths(
                crate::git::StagedChangeKind::Added,
                "one.txt",
                None,
            ),
            crate::git::StagedFile::from_display_paths(
                crate::git::StagedChangeKind::Modified,
                "two.txt",
                None,
            ),
        ],
        ..Default::default()
    });
    focus(&mut app, Focus::StagedChanges);
    app.handle(AppEvent::Down);
    app.handle(AppEvent::Space);

    let AppAction::Submit(intent) = app.handle(AppEvent::Submit) else {
        panic!("valid form should submit");
    };
    assert_eq!(intent.draft.message, "add endpoint");
    assert!(!intent.sign);
    assert_eq!(
        intent.excluded_files,
        vec![crate::git::StagedFile::from_display_paths(
            crate::git::StagedChangeKind::Modified,
            "two.txt",
            None,
        )]
    );
}

#[test]
fn preview_uses_the_canonical_formatter_for_incomplete_forms() {
    let mut app = App::new(false);
    assert_eq!(app.preview(), "feat: ");

    app.form.scope = Input::new("api".to_owned());
    app.form.breaking = true;
    app.form.message = Input::new("add endpoint".to_owned());
    app.form.issue = Input::new("42".to_owned());
    assert_eq!(app.preview(), "feat(api)!: add endpoint (#42)");
}

#[test]
fn preview_omits_an_invalid_issue_until_submission() {
    let mut app = App::new(false);
    app.form.message = Input::new("add endpoint".to_owned());
    app.form.issue = Input::new("not-a-number".to_owned());

    assert_eq!(app.preview(), "feat: add endpoint");
    assert_eq!(
        app.draft(),
        Err(vec![ValidationError {
            field: DraftField::Issue,
            kind: ValidationErrorKind::InvalidDecimal,
        }])
    );
}

#[test]
fn preview_can_expand_scroll_and_restore_the_form() {
    let mut app = App::new(false);
    app.set_preview_scroll_limits(3, Some(8));
    app.form.message = Input::new("add endpoint".to_owned());
    app.form.body = Input::new("one\ntwo\nthree".to_owned());
    focus(&mut app, Focus::Preview);

    app.handle(AppEvent::Enter);
    assert!(matches!(app.mode, Mode::PreviewExpanded));
    app.handle(AppEvent::Down);
    assert_eq!(app.preview_state.scroll, 1);
    app.handle(AppEvent::Edit(Edit::End));
    assert_eq!(app.preview_state.scroll, 8);
    app.handle(AppEvent::Edit(Edit::Home));
    assert_eq!(app.preview_state.scroll, 0);
    app.handle(AppEvent::Help);
    app.handle(AppEvent::Escape);
    assert!(matches!(app.mode, Mode::PreviewExpanded));
    app.handle(AppEvent::Escape);
    assert!(matches!(app.mode, Mode::Form));
    assert_eq!(app.focus, Focus::Preview);
}

#[test]
fn preview_scrolls_before_arrow_keys_leave_its_boundaries() {
    let mut app = App::new(false);
    app.set_preview_scroll_limits(2, None);
    focus(&mut app, Focus::Preview);

    app.handle(AppEvent::Down);
    assert_eq!(app.focus, Focus::Preview);
    assert_eq!(app.preview_state.scroll, 1);
    app.handle(AppEvent::Down);
    assert_eq!(app.preview_state.scroll, 2);
    app.handle(AppEvent::Down);
    assert_eq!(app.focus, Focus::Submit);

    app.handle(AppEvent::Up);
    assert_eq!(app.focus, Focus::Preview);
    app.handle(AppEvent::Up);
    assert_eq!(app.preview_state.scroll, 1);
    app.handle(AppEvent::Up);
    assert_eq!(app.preview_state.scroll, 0);
    app.handle(AppEvent::Up);
    assert_eq!(app.focus, Focus::StagedChanges);
}

#[test]
fn preview_scroll_resets_when_the_draft_changes() {
    let mut app = App::new(false);
    app.preview_state.scroll = 8;
    focus(&mut app, Focus::Message);

    app.handle(AppEvent::Edit(Edit::Insert('a')));

    assert_eq!(app.preview_state.scroll, 0);
}

#[test]
fn body_and_footer_editor_build_the_canonical_preview() {
    let mut app = App::new(false);
    app.form.message = Input::new("add endpoint".to_owned());
    focus(&mut app, Focus::Body);
    app.handle(AppEvent::Paste(
        "Explain the endpoint\n\nWith examples".to_owned(),
    ));
    focus(&mut app, Focus::Footers);
    app.handle(AppEvent::Edit(Edit::Insert('a')));
    app.handle(AppEvent::Edit(Edit::Insert('c')));
    app.handle(AppEvent::Enter);
    let Mode::FooterEditor(editor) = &mut app.mode else {
        panic!("footer editor should open");
    };
    editor.token = Input::new("Closes".to_owned());
    editor.value = Input::new("#42".to_owned());
    app.handle(AppEvent::Submit);
    assert_eq!(
        app.preview(),
        "feat: add endpoint\n\nExplain the endpoint\n\nWith examples\n\nCloses: #42"
    );
}

#[test]
fn footer_editor_can_add_breaking_delete_and_reorder() {
    let mut app = App::new(false);
    focus(&mut app, Focus::Footers);
    app.handle(AppEvent::Space);
    let Mode::FooterEditor(editor) = &mut app.mode else {
        panic!("footer editor should open");
    };
    editor.value = Input::new("API changed".to_owned());
    app.handle(AppEvent::Submit);
    app.handle(AppEvent::Edit(Edit::Insert('a')));
    app.handle(AppEvent::Edit(Edit::Insert('r')));
    app.handle(AppEvent::Enter);
    let Mode::FooterEditor(editor) = &mut app.mode else {
        panic!("footer editor should open after choosing a name");
    };
    editor.value = Input::new("#9".to_owned());
    app.handle(AppEvent::Submit);
    app.handle(AppEvent::MoveFooter(-1));
    assert_eq!(app.form.footers[0].token, "Refs");
    app.handle(AppEvent::Edit(Edit::Delete));
    assert_eq!(app.form.footers.len(), 1);

    app.handle(AppEvent::Enter);
    let Mode::FooterEditor(editor) = &mut app.mode else {
        panic!("selected footer should open for editing");
    };
    editor.value = Input::new("Updated API change".to_owned());
    app.handle(AppEvent::Submit);
    assert_eq!(app.form.footers[0].value, "Updated API change");
}

#[test]
fn footer_editor_only_allows_multiline_paste_in_value() {
    let mut app = App::new(false);
    focus(&mut app, Focus::Footers);
    app.handle(AppEvent::Space);
    let Mode::FooterEditor(editor) = &mut app.mode else {
        panic!("footer editor should open");
    };
    editor.token = Input::default();
    editor.focus = FooterEditorFocus::Name;

    app.handle(AppEvent::Paste("Closes\r\n#42".to_owned()));
    let Mode::FooterEditor(editor) = &mut app.mode else {
        panic!("footer editor should remain open");
    };
    assert_eq!(editor.token.to_string(), "Closes #42");

    editor.focus = FooterEditorFocus::Value;
    app.handle(AppEvent::Paste("first\r\nsecond".to_owned()));
    let Mode::FooterEditor(editor) = &app.mode else {
        panic!("footer editor should remain open");
    };
    assert_eq!(editor.value.to_string(), "first\nsecond");
}

#[test]
fn footer_name_picker_supports_standard_custom_and_cancelled_additions() {
    let mut app = App::new(false);
    focus(&mut app, Focus::Footers);
    app.handle(AppEvent::Edit(Edit::Insert('a')));
    assert!(matches!(app.mode, Mode::FooterNamePicker(_)));
    app.handle(AppEvent::Edit(Edit::Insert('x')));
    app.handle(AppEvent::Enter);
    let Mode::FooterEditor(editor) = &app.mode else {
        panic!("custom footer editor should open");
    };
    assert_eq!(editor.token.to_string(), "x");
    assert_eq!(editor.focus, FooterEditorFocus::Value);
    app.handle(AppEvent::Escape);
    assert!(matches!(app.mode, Mode::Form));
    assert!(app.form.footers.is_empty());

    app.handle(AppEvent::Edit(Edit::Insert('a')));
    app.handle(AppEvent::Down);
    app.handle(AppEvent::Enter);
    let Mode::FooterEditor(editor) = &app.mode else {
        panic!("standard footer editor should open");
    };
    assert_eq!(editor.token.to_string(), "Closes");
}

#[test]
fn footer_editor_focus_wraps_in_both_directions() {
    let mut app = App::new(false);
    focus(&mut app, Focus::Footers);
    app.handle(AppEvent::Edit(Edit::Insert('a')));
    app.handle(AppEvent::Enter);
    app.handle(AppEvent::BackTab);
    app.handle(AppEvent::BackTab);
    let Mode::FooterEditor(editor) = &app.mode else {
        panic!("footer editor should remain open");
    };
    assert_eq!(editor.focus, FooterEditorFocus::Save);
}

#[test]
fn footer_navigation_leaves_at_boundaries_and_can_remove_every_footer() {
    let mut app = App::new(false);
    app.form.footers = vec![
        Footer::new("Refs".to_owned(), "#1".to_owned()),
        Footer::new("Closes".to_owned(), "#2".to_owned()),
    ];
    focus(&mut app, Focus::Footers);

    app.handle(AppEvent::Down);
    assert_eq!(app.footer_selected, 1);
    app.handle(AppEvent::Down);
    assert_eq!(app.focus, Focus::Issue);
    app.handle(AppEvent::Up);
    assert_eq!(app.focus, Focus::Footers);
    app.handle(AppEvent::Edit(Edit::Delete));
    app.handle(AppEvent::Edit(Edit::Delete));
    assert!(app.form.footers.is_empty());
    app.handle(AppEvent::Down);
    assert_eq!(app.focus, Focus::Issue);
}
