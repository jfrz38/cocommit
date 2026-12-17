//! Application state and state transitions.

use tui_input::{Input, InputRequest};

use crate::{
    commit::{CommitDraft, MessagePolicy, SubjectPolicy, ValidationError},
    settings::{AccentColor, ComposerDefaults, UiSections},
    staging::{StagedChanges, StagedFile},
};

mod footer_editor;
mod form;
mod input;
mod interaction;
mod navigation;
mod picker;
mod preview_state;

pub use footer_editor::{FooterEditorFocus, FooterEditorState};
pub use form::FormState;
pub use picker::{FooterNamePickerState, TypeChoice, TypePickerState};
pub use preview_state::PreviewState;
use staged_selection::{StagedSelection, ToggleResult};

mod staged_selection;

#[cfg(test)]
use crate::commit::Footer;

pub use crate::commit::policy::DEFAULT_TYPES as STANDARD_TYPES;
pub const MAX_TYPE_LENGTH: usize = 64;
pub const MAX_SCOPE_LENGTH: usize = 128;
pub const MAX_MESSAGE_LENGTH: usize = 512;
pub const MAX_ISSUE_LENGTH: usize = 20;
pub const MAX_BODY_LENGTH: usize = 4096;
pub const MAX_FOOTER_TOKEN_LENGTH: usize = 64;
pub const MAX_FOOTER_VALUE_LENGTH: usize = 2048;
pub const MAX_FOOTERS: usize = 32;
pub const MAX_PASTE_LENGTH: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    CommitType,
    Scope,
    Breaking,
    Message,
    Body,
    Footers,
    Issue,
    Sign,
    StagedChanges,
    Preview,
    Submit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    Insert(char),
    Backspace,
    Delete,
    DeletePreviousWord,
    DeleteNextWord,
    DeleteToLineStart,
    DeleteToLineEnd,
    PreviousChar,
    NextChar,
    PreviousWord,
    NextWord,
    Home,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEvent {
    Tab,
    BackTab,
    Enter,
    Submit,
    Space,
    Escape,
    Cancel,
    Up,
    Down,
    Edit(Edit),
    Paste(String),
    Resize(u16, u16),
    Help,
    MoveFooter(isize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppAction {
    Continue,
    Cancel,
    Submit(SubmissionIntent),
}

/// A validated commit request ready for execution after terminal restoration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmissionIntent {
    pub draft: CommitDraft,
    pub sign: bool,
    pub excluded_files: Vec<StagedFile>,
}

#[derive(Debug, Clone)]
pub enum Mode {
    Form,
    TypePicker(TypePickerState),
    ScopePicker(TypePickerState),
    FooterNamePicker(FooterNamePickerState),
    FooterEditor(FooterEditorState),
    PreviewExpanded,
    Help(Box<Mode>),
}

#[derive(Debug, Clone)]
pub struct App {
    form: FormState,
    focus: Focus,
    mode: Mode,
    sign: bool,
    sections: UiSections,
    accent_color: AccentColor,
    head_label: Option<String>,
    update_version: Option<String>,
    staged_selection: StagedSelection,
    footer_selected: usize,
    preview_state: PreviewState,
    message_policy: MessagePolicy,
    feedback: Feedback,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Feedback {
    pub(crate) validation_error: Option<ValidationError>,
    pub(crate) input_error: Option<InputError>,
    pub(crate) operation_status: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InputError {
    ControlCharacter,
    FieldTooLong,
    InvalidScopeCharacter,
    TooManyFooters,
    PasteUnsupportedContent,
    PasteExceedsFieldLimit,
}

impl App {
    pub fn new(sign: bool) -> Self {
        Self {
            form: FormState {
                commit_type: Input::new("feat".to_owned()),
                scope: Input::default(),
                breaking: false,
                message: Input::default(),
                body: Input::default(),
                issue: Input::default(),
                footers: Vec::new(),
            },
            focus: Focus::CommitType,
            mode: Mode::Form,
            sign,
            sections: UiSections::default(),
            accent_color: AccentColor::default(),
            head_label: None,
            update_version: None,
            staged_selection: StagedSelection::default(),
            footer_selected: 0,
            preview_state: PreviewState::default(),
            message_policy: MessagePolicy::default(),
            feedback: Feedback::default(),
        }
    }

    pub fn with_message_policy(mut self, policy: &MessagePolicy) -> Self {
        self.message_policy = policy.clone();
        if self.sections.commit_type
            && policy.types_are_restricted
            && !policy.types.contains(&self.form.commit_type.to_string())
        {
            self.form.commit_type = Input::new(policy.types.first().cloned().unwrap_or_default());
        }
        self
    }

    pub fn with_sections(mut self, mut sections: UiSections) -> Self {
        if !sections.commit_type {
            sections.scope = false;
            sections.breaking = false;
        }
        self.sections = sections;
        if !sections.commit_type {
            self.form.commit_type = Input::default();
        }
        if !sections.scope {
            self.form.scope = Input::default();
        }
        if !sections.breaking {
            self.form.breaking = false;
        }
        if !sections.body {
            self.form.body = Input::default();
        }
        if !sections.footers {
            self.form.footers.clear();
        }
        if !sections.issue {
            self.form.issue = Input::default();
        }
        self.staged_selection.set_enabled(sections.staged_changes);
        self.ensure_visible_focus();
        self
    }

    pub fn with_accent_color(mut self, accent_color: AccentColor) -> Self {
        self.accent_color = accent_color;
        self
    }

    pub fn with_update_version(mut self, version: impl Into<String>) -> Self {
        self.set_update_version(version);
        self
    }

    pub fn with_head_label(mut self, label: impl Into<String>) -> Self {
        self.head_label = Some(label.into());
        self
    }

    pub fn set_update_version(&mut self, version: impl Into<String>) {
        self.update_version = Some(version.into());
    }

    pub fn with_defaults(mut self, defaults: &ComposerDefaults) -> Self {
        if self.sections.commit_type
            && let Some(commit_type) = &defaults.commit_type
        {
            self.form.commit_type = Input::new(commit_type.clone());
        }
        if self.sections.scope
            && let Some(scope) = &defaults.scope
        {
            self.form.scope = Input::new(scope.clone());
        }
        if self.sections.body
            && let Some(body) = &defaults.body
        {
            self.form.body = Input::new(body.clone());
        }
        if self.sections.issue
            && let Some(issue) = &defaults.issue
        {
            self.form.issue = Input::new(issue.clone());
        }
        self
    }

    pub fn form(&self) -> &FormState {
        &self.form
    }

    pub fn focus(&self) -> Focus {
        self.focus
    }

    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    pub fn sign(&self) -> bool {
        self.sign
    }

    pub fn sections(&self) -> UiSections {
        self.sections
    }

    pub fn accent_color(&self) -> AccentColor {
        self.accent_color
    }

    pub fn update_version(&self) -> Option<&str> {
        self.update_version.as_deref()
    }

    pub fn head_label(&self) -> Option<&str> {
        self.head_label.as_deref()
    }

    pub fn footer_selected(&self) -> usize {
        self.footer_selected
    }

    pub fn preview_state(&self) -> &PreviewState {
        &self.preview_state
    }

    pub(crate) fn feedback(&self) -> &Feedback {
        &self.feedback
    }

    pub fn visible_focuses(&self) -> Vec<Focus> {
        [
            self.sections.commit_type.then_some(Focus::CommitType),
            self.sections.scope.then_some(Focus::Scope),
            self.sections.breaking.then_some(Focus::Breaking),
            Some(Focus::Message),
            self.sections.body.then_some(Focus::Body),
            self.sections.footers.then_some(Focus::Footers),
            self.sections.issue.then_some(Focus::Issue),
            self.sections.sign.then_some(Focus::Sign),
            self.sections.staged_changes.then_some(Focus::StagedChanges),
            Some(Focus::Preview),
            Some(Focus::Submit),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub fn subject_policy(&self) -> &SubjectPolicy {
        &self.message_policy.subject
    }

    pub fn has_scope_suggestions(&self) -> bool {
        !self.message_policy.scope_suggestions.is_empty()
    }

    pub fn types_are_restricted(&self) -> bool {
        self.message_policy.types_are_restricted
    }

    pub fn type_choices(&self, picker: &TypePickerState) -> Vec<TypeChoice> {
        picker.choices_for(&self.message_policy)
    }

    pub fn scope_choices(&self, picker: &TypePickerState) -> Vec<TypeChoice> {
        picker.scope_choices_for(&self.message_policy)
    }

    pub fn draft(&self) -> Result<CommitDraft, Vec<ValidationError>> {
        self.form.draft(self.sections, &self.message_policy)
    }

    pub fn set_staged_changes(&mut self, staged_changes: StagedChanges) {
        self.staged_selection
            .replace(staged_changes, self.sections.staged_changes);
    }

    pub fn staged_changes(&self) -> &StagedChanges {
        self.staged_selection.changes()
    }

    pub fn staged_selected(&self) -> usize {
        self.staged_selection.selected()
    }

    /// Synchronizes preview scroll limits calculated from the current terminal viewport.
    pub fn set_preview_scroll_limits(&mut self, form_limit: u16, expanded_limit: Option<u16>) {
        self.preview_state
            .set_limits(form_limit, expanded_limit, self.preview_is_expanded());
    }

    pub fn staged_file_is_included(&self, index: usize) -> bool {
        self.staged_selection.is_included(index)
    }

    pub fn included_staged_count(&self) -> usize {
        self.staged_selection.included_count()
    }

    pub fn excluded_staged_files(&self) -> Vec<StagedFile> {
        self.staged_selection.excluded_files()
    }

    fn set_operation_error(&mut self, message: impl Into<String>) {
        self.feedback.operation_status = Some(message.into());
    }

    /// Renders the current form state without requiring it to be valid for submission.
    pub fn preview(&self) -> String {
        let issue = self
            .sections
            .issue
            .then(|| {
                CommitDraft::parse_issue(&self.form.issue.to_string())
                    .ok()
                    .flatten()
            })
            .flatten();
        self.form
            .project(self.sections, issue)
            .render_message_with_policy(&self.message_policy)
    }

    pub fn handle(&mut self, event: AppEvent) -> AppAction {
        if matches!(event, AppEvent::Help) {
            self.toggle_help();
            return AppAction::Continue;
        }
        if matches!(event, AppEvent::Escape) && matches!(self.mode, Mode::Help(_)) {
            self.close_help();
            return AppAction::Continue;
        }
        match &mut self.mode {
            Mode::Form => self.handle_form(event),
            Mode::TypePicker(_) => self.handle_type_picker(event),
            Mode::ScopePicker(_) => self.handle_scope_picker(event),
            Mode::FooterNamePicker(_) => self.handle_footer_name_picker(event),
            Mode::FooterEditor(_) => self.handle_footer_editor(event),
            Mode::PreviewExpanded => self.handle_preview_expanded(event),
            Mode::Help(_previous) => match event {
                AppEvent::Cancel => AppAction::Cancel,
                _ => AppAction::Continue,
            },
        }
    }

    fn toggle_help(&mut self) {
        self.mode = match std::mem::replace(&mut self.mode, Mode::Form) {
            Mode::Help(previous) => *previous,
            previous => Mode::Help(Box::new(previous)),
        };
    }

    fn close_help(&mut self) {
        if let Mode::Help(previous) = std::mem::replace(&mut self.mode, Mode::Form) {
            self.mode = *previous;
        }
    }
}

impl Edit {
    fn apply(self, input: &mut Input) {
        let request = match self {
            Self::DeleteToLineStart | Self::DeleteToLineEnd => {
                let value = input.to_string();
                let cursor = input.cursor();
                if self == Self::DeleteToLineStart {
                    let start = value
                        .chars()
                        .take(cursor)
                        .enumerate()
                        .filter_map(|(index, character)| (character == '\n').then_some(index + 1))
                        .last()
                        .unwrap_or(0);
                    while input.cursor() > start {
                        input.handle(InputRequest::DeletePrevChar);
                    }
                } else {
                    let count = value
                        .chars()
                        .skip(cursor)
                        .take_while(|character| *character != '\n')
                        .count();
                    let remaining = value.chars().count() - count;
                    while input.value().chars().count() > remaining {
                        input.handle(InputRequest::DeleteNextChar);
                    }
                }
                return;
            }
            Self::Insert(character) => InputRequest::InsertChar(character),
            Self::Backspace => InputRequest::DeletePrevChar,
            Self::Delete => InputRequest::DeleteNextChar,
            Self::DeletePreviousWord => InputRequest::DeletePrevWord,
            Self::DeleteNextWord => InputRequest::DeleteNextWord,
            Self::PreviousChar => InputRequest::GoToPrevChar,
            Self::NextChar => InputRequest::GoToNextChar,
            Self::PreviousWord => InputRequest::GoToPrevWord,
            Self::NextWord => InputRequest::GoToNextWord,
            Self::Home => InputRequest::GoToStart,
            Self::End => InputRequest::GoToEnd,
        };
        input.handle(request);
    }
}

#[cfg(test)]
mod tests;
