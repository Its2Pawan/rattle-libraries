//! rattle-discord-commands — Discord slash-command payload builders for the
//! Rattle libraries monorepo, companion to `rattle-discord`.
//!
//! This crate is *payload builders only*: it builds and validates the JSON
//! strings for registering application (slash) commands and for answering
//! interactions (pong, deferred, message, autocomplete). It performs **no
//! HTTP** and opens no socket; sending a payload to Discord additionally
//! needs an HTTP client (`rattle-http`) and a TLS layer, and receiving
//! interactions needs a Gateway/WebSocket or webhook endpoint.
//!
//! Written in a Rattle Rust-dialect compatible subset of Rust, `std` only,
//! zero external crates, standalone (its own small JSON string escaper, no
//! dependency on `rattle-json` or `rattle-discord`), so it compiles and
//! tests with plain `rustc --edition 2021 --test src/lib.rs`. It is
//! rustc-tested, **not** yet verified with the Rattle compiler.
//!
//! # Contract
//!
//! - Builders validate on [`SlashCommandBuilder::build`]; a built
//!   [`SlashCommand`] is always valid, so [`SlashCommand::to_json`] is
//!   infallible and returns the payload `String` directly.
//! - Every validation failure is a [`Error`] with a human-readable message
//!   naming the offending field/value and the Discord limit involved.
//! - JSON field order is fixed and documented per type, so payloads are
//!   byte-for-byte deterministic for a given builder input.
//! - Name validation is intentionally stricter than Discord's Unicode
//!   rule: ASCII lowercase letters, digits, `-` and `_` only (see
//!   [`validate_name`]).

use std::fmt;

// ---------------------------------------------------------------------------
// Limits (Discord application-command rules)
// ---------------------------------------------------------------------------

/// Maximum length of a command / subcommand / group / option name.
pub const MAX_NAME_LEN: usize = 32;
/// Maximum length of a description.
pub const MAX_DESCRIPTION_LEN: usize = 100;
/// Maximum options (or subcommands) at any one level.
pub const MAX_OPTIONS: usize = 25;
/// Maximum choices on one option / in one autocomplete result.
pub const MAX_CHOICES: usize = 25;
/// Maximum length of a choice name.
pub const MAX_CHOICE_NAME_LEN: usize = 100;
/// Maximum length of a string choice value.
pub const MAX_CHOICE_STRING_VALUE_LEN: usize = 100;
/// Maximum length of message-response content.
pub const MAX_CONTENT_LEN: usize = 2000;

/// Discord option type code for a subcommand.
pub const SUB_COMMAND_TYPE: u8 = 1;
/// Discord option type code for a subcommand group.
pub const SUB_COMMAND_GROUP_TYPE: u8 = 2;
/// Discord command type code for a chat-input (slash) command.
pub const CHAT_INPUT_TYPE: u8 = 1;

/// Interaction response type: Pong (answer to a Ping).
pub const RESPONSE_PONG: u8 = 1;
/// Interaction response type: ChannelMessageWithSource.
pub const RESPONSE_MESSAGE: u8 = 4;
/// Interaction response type: DeferredChannelMessageWithSource.
pub const RESPONSE_DEFERRED: u8 = 5;
/// Interaction response type: ApplicationCommandAutocompleteResult.
pub const RESPONSE_AUTOCOMPLETE: u8 = 8;
/// Message flag: ephemeral (only the invoking user sees it).
pub const FLAG_EPHEMERAL: u64 = 64;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Name failed [`validate_name`]; message says why.
    InvalidName(String),
    /// Description was empty or longer than [`MAX_DESCRIPTION_LEN`] chars.
    InvalidDescription(String),
    /// A Discord count limit was exceeded: (what, limit, actual).
    TooMany(&'static str, usize, usize),
    /// A required option appeared after an optional one (option name).
    RequiredAfterOptional(String),
    /// Two entries at the same level share a name.
    DuplicateName(String),
    /// A choice was invalid for its option (message says why).
    InvalidChoice(String),
    /// Mutually exclusive things were combined (message says what).
    Conflict(String),
    /// A required collection was empty (message says which).
    Empty(&'static str),
    /// Message-response content was empty.
    EmptyContent,
    /// Message-response content exceeded [`MAX_CONTENT_LEN`] chars (actual).
    ContentTooLong(usize),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidName(m) => write!(f, "invalid name: {}", m),
            Error::InvalidDescription(m) => write!(f, "invalid description: {}", m),
            Error::TooMany(what, limit, actual) => {
                write!(f, "too many {}: limit is {}, got {}", what, limit, actual)
            }
            Error::RequiredAfterOptional(name) => write!(
                f,
                "required option '{}' must come before optional options",
                name
            ),
            Error::DuplicateName(name) => {
                write!(f, "duplicate name '{}' at the same level", name)
            }
            Error::InvalidChoice(m) => write!(f, "invalid choice: {}", m),
            Error::Conflict(m) => write!(f, "conflicting options: {}", m),
            Error::Empty(what) => write!(f, "{} must not be empty", what),
            Error::EmptyContent => write!(f, "message content must not be empty"),
            Error::ContentTooLong(n) => write!(
                f,
                "message content exceeds limit {} chars (got {})",
                MAX_CONTENT_LEN, n
            ),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

// ---------------------------------------------------------------------------
// Minimal JSON string escaping (standalone, own implementation)
// ---------------------------------------------------------------------------

/// Escape a string for inclusion inside a JSON string literal.
/// The returned text does *not* include the surrounding quotes.
/// Quotes, backslashes and control characters are escaped (`\n`, `\r`,
/// `\t`, `\b`, `\f`, otherwise `\u00XX`); all other characters, including
/// non-ASCII Unicode, pass through unchanged as UTF-8, which is valid JSON.
pub fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", json_escape(s))
}

// ---------------------------------------------------------------------------
// Validation helpers
// ---------------------------------------------------------------------------

/// Validate a command/subcommand/group/option name.
///
/// Contract: 1–32 characters, ASCII lowercase letters (`a`–`z`), digits,
/// `-` and `_` only. This is stricter than Discord's rule (which also
/// allows some Unicode letters); anything this accepts, Discord accepts.
pub fn validate_name(name: &str) -> Result<()> {
    let len = name.chars().count();
    if len == 0 {
        return Err(Error::InvalidName("name must not be empty".to_string()));
    }
    if len > MAX_NAME_LEN {
        return Err(Error::InvalidName(format!(
            "'{}' is {} chars, limit is {}",
            name, len, MAX_NAME_LEN
        )));
    }
    for ch in name.chars() {
        if !(ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_') {
            return Err(Error::InvalidName(format!(
                "'{}' contains '{}'; only lowercase letters, digits, '-' and '_' are allowed",
                name, ch
            )));
        }
    }
    Ok(())
}

/// Validate a description: 1–100 characters (counted as Unicode chars).
pub fn validate_description(description: &str) -> Result<()> {
    let len = description.chars().count();
    if len == 0 {
        return Err(Error::InvalidDescription(
            "description must not be empty".to_string(),
        ));
    }
    if len > MAX_DESCRIPTION_LEN {
        return Err(Error::InvalidDescription(format!(
            "description is {} chars, limit is {}",
            len, MAX_DESCRIPTION_LEN
        )));
    }
    Ok(())
}

fn check_duplicates(names: &[&str]) -> Result<()> {
    for i in 0..names.len() {
        for j in (i + 1)..names.len() {
            if names[i] == names[j] {
                return Err(Error::DuplicateName(names[i].to_string()));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Option types & choices
// ---------------------------------------------------------------------------

/// Discord application-command option types, with their wire type codes.
///
/// Subcommand (1) and subcommand-group (2) are modelled by [`SubCommand`]
/// and [`SubCommandGroup`], not by this enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionType {
    String,
    Integer,
    Boolean,
    User,
    Channel,
    Role,
    Mentionable,
    Number,
    Attachment,
}

impl OptionType {
    /// Discord wire type code: String 3, Integer 4, Boolean 5, User 6,
    /// Channel 7, Role 8, Mentionable 9, Number 10, Attachment 11.
    pub fn code(self) -> u8 {
        match self {
            OptionType::String => 3,
            OptionType::Integer => 4,
            OptionType::Boolean => 5,
            OptionType::User => 6,
            OptionType::Channel => 7,
            OptionType::Role => 8,
            OptionType::Mentionable => 9,
            OptionType::Number => 10,
            OptionType::Attachment => 11,
        }
    }

    /// Whether Discord allows `choices` / `autocomplete` on this type
    /// (only String, Integer and Number).
    pub fn supports_choices(self) -> bool {
        matches!(
            self,
            OptionType::String | OptionType::Integer | OptionType::Number
        )
    }
}

/// A choice value. The variant must match the option type (an `Integer`
/// value is also accepted for a `Number` option; a `Number` value is not
/// accepted for an `Integer` option).
#[derive(Debug, Clone, PartialEq)]
pub enum ChoiceValue {
    String(String),
    Integer(i64),
    Number(f64),
}

impl From<&str> for ChoiceValue {
    fn from(v: &str) -> Self {
        ChoiceValue::String(v.to_string())
    }
}
impl From<String> for ChoiceValue {
    fn from(v: String) -> Self {
        ChoiceValue::String(v)
    }
}
impl From<i64> for ChoiceValue {
    fn from(v: i64) -> Self {
        ChoiceValue::Integer(v)
    }
}
impl From<f64> for ChoiceValue {
    fn from(v: f64) -> Self {
        ChoiceValue::Number(v)
    }
}

impl ChoiceValue {
    fn to_json(&self) -> String {
        match self {
            ChoiceValue::String(s) => quoted(s),
            ChoiceValue::Integer(n) => n.to_string(),
            // f64 Display never uses exponent form for typical magnitudes
            // and prints whole values without a fraction ("2"), which is
            // a valid JSON number. Non-finite values are rejected at
            // validation time, so they never reach here via a builder.
            ChoiceValue::Number(n) => format!("{}", n),
        }
    }

    /// Validate the value on its own (string length, finiteness).
    fn validate(&self) -> Result<()> {
        match self {
            ChoiceValue::String(s) => {
                let len = s.chars().count();
                if len > MAX_CHOICE_STRING_VALUE_LEN {
                    return Err(Error::InvalidChoice(format!(
                        "string choice value is {} chars, limit is {}",
                        len, MAX_CHOICE_STRING_VALUE_LEN
                    )));
                }
                Ok(())
            }
            ChoiceValue::Number(n) if !n.is_finite() => Err(Error::InvalidChoice(
                "number choice value must be finite".to_string(),
            )),
            _ => Ok(()),
        }
    }
}

/// One predefined choice for an option, or one autocomplete suggestion.
///
/// JSON shape: `{"name":"...","value":...}`.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    name: String,
    value: ChoiceValue,
}

impl Choice {
    pub fn new(name: &str, value: impl Into<ChoiceValue>) -> Choice {
        Choice {
            name: name.to_string(),
            value: value.into(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn value(&self) -> &ChoiceValue {
        &self.value
    }

    /// Contract: name 1–100 chars; value valid per [`ChoiceValue`].
    /// Type-matching against an option happens in option validation.
    pub fn validate(&self) -> Result<()> {
        let len = self.name.chars().count();
        if len == 0 {
            return Err(Error::InvalidChoice(
                "choice name must not be empty".to_string(),
            ));
        }
        if len > MAX_CHOICE_NAME_LEN {
            return Err(Error::InvalidChoice(format!(
                "choice name is {} chars, limit is {}",
                len, MAX_CHOICE_NAME_LEN
            )));
        }
        self.value.validate()
    }

    fn to_json(&self) -> String {
        format!(
            "{{\"name\":{},\"value\":{}}}",
            quoted(&self.name),
            self.value.to_json()
        )
    }
}

fn choices_json(choices: &[Choice]) -> String {
    let parts: Vec<String> = choices.iter().map(|c| c.to_json()).collect();
    format!("[{}]", parts.join(","))
}

fn validate_choices(choices: &[Choice]) -> Result<()> {
    if choices.len() > MAX_CHOICES {
        return Err(Error::TooMany("choices", MAX_CHOICES, choices.len()));
    }
    for choice in choices {
        choice.validate()?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Command options
// ---------------------------------------------------------------------------

/// One slash-command option.
///
/// JSON shape, fixed field order:
/// `{"name":"...","description":"...","type":3}` plus
/// `"required":true` only when required, `"choices":[...]` only when
/// non-empty, `"autocomplete":true` only when enabled.
///
/// Validation is deferred: an option is checked by
/// [`CommandOption::validate`], which the command builder calls from
/// [`SlashCommandBuilder::build`].
#[derive(Debug, Clone, PartialEq)]
pub struct CommandOption {
    name: String,
    description: String,
    option_type: OptionType,
    required: bool,
    choices: Vec<Choice>,
    autocomplete: bool,
}

impl CommandOption {
    pub fn new(name: &str, description: &str, option_type: OptionType) -> CommandOption {
        CommandOption {
            name: name.to_string(),
            description: description.to_string(),
            option_type,
            required: false,
            choices: Vec::new(),
            autocomplete: false,
        }
    }

    pub fn required(mut self, required: bool) -> CommandOption {
        self.required = required;
        self
    }

    /// Append one choice. At most [`MAX_CHOICES`]; only for
    /// String/Integer/Number options; cannot combine with autocomplete.
    pub fn choice(mut self, name: &str, value: impl Into<ChoiceValue>) -> CommandOption {
        self.choices.push(Choice::new(name, value));
        self
    }

    /// Enable autocomplete. Only for String/Integer/Number options;
    /// cannot combine with choices (Discord rule).
    pub fn autocomplete(mut self, autocomplete: bool) -> CommandOption {
        self.autocomplete = autocomplete;
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub fn option_type(&self) -> OptionType {
        self.option_type
    }
    pub fn is_required(&self) -> bool {
        self.required
    }
    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }
    pub fn is_autocomplete(&self) -> bool {
        self.autocomplete
    }

    /// Contract: valid name/description; choices and autocomplete only
    /// where Discord allows them, never together; choice values match
    /// the option type (Integer values also fit Number options).
    pub fn validate(&self) -> Result<()> {
        validate_name(&self.name)?;
        validate_description(&self.description)?;
        if !self.choices.is_empty() && !self.option_type.supports_choices() {
            return Err(Error::InvalidChoice(format!(
                "option '{}' of type {:?} cannot have choices",
                self.name, self.option_type
            )));
        }
        if self.autocomplete && !self.option_type.supports_choices() {
            return Err(Error::Conflict(format!(
                "option '{}' of type {:?} cannot use autocomplete",
                self.name, self.option_type
            )));
        }
        if self.autocomplete && !self.choices.is_empty() {
            return Err(Error::Conflict(format!(
                "option '{}' cannot have both choices and autocomplete",
                self.name
            )));
        }
        validate_choices(&self.choices)?;
        for choice in &self.choices {
            let ok = match (self.option_type, &choice.value) {
                (OptionType::String, ChoiceValue::String(_)) => true,
                (OptionType::Integer, ChoiceValue::Integer(_)) => true,
                (OptionType::Number, ChoiceValue::Number(_)) => true,
                (OptionType::Number, ChoiceValue::Integer(_)) => true,
                _ => false,
            };
            if !ok {
                return Err(Error::InvalidChoice(format!(
                    "choice '{}' value does not match option '{}' type {:?}",
                    choice.name, self.name, self.option_type
                )));
            }
        }
        Ok(())
    }

    fn to_json(&self) -> String {
        let mut out = format!(
            "{{\"name\":{},\"description\":{},\"type\":{}",
            quoted(&self.name),
            quoted(&self.description),
            self.option_type.code()
        );
        if self.required {
            out.push_str(",\"required\":true");
        }
        if !self.choices.is_empty() {
            out.push_str(&format!(",\"choices\":{}", choices_json(&self.choices)));
        }
        if self.autocomplete {
            out.push_str(",\"autocomplete\":true");
        }
        out.push('}');
        out
    }
}

/// Validate one level of plain options: count, duplicates, each option,
/// and required-before-optional ordering.
fn validate_options(options: &[CommandOption]) -> Result<()> {
    if options.len() > MAX_OPTIONS {
        return Err(Error::TooMany("options", MAX_OPTIONS, options.len()));
    }
    let names: Vec<&str> = options.iter().map(|o| o.name()).collect();
    check_duplicates(&names)?;
    let mut seen_optional = false;
    for option in options {
        option.validate()?;
        if option.required && seen_optional {
            return Err(Error::RequiredAfterOptional(option.name.clone()));
        }
        if !option.required {
            seen_optional = true;
        }
    }
    Ok(())
}

fn options_json(options: &[CommandOption]) -> String {
    let parts: Vec<String> = options.iter().map(|o| o.to_json()).collect();
    format!("[{}]", parts.join(","))
}

// ---------------------------------------------------------------------------
// Subcommands & groups
// ---------------------------------------------------------------------------

/// A subcommand: a named leaf under a command or a group, with its own
/// options (at most [`MAX_OPTIONS`], required ones first).
///
/// JSON shape: `{"name":"...","description":"...","type":1}` plus
/// `"options":[...]` only when non-empty.
#[derive(Debug, Clone, PartialEq)]
pub struct SubCommand {
    name: String,
    description: String,
    options: Vec<CommandOption>,
}

impl SubCommand {
    pub fn new(name: &str, description: &str) -> SubCommand {
        SubCommand {
            name: name.to_string(),
            description: description.to_string(),
            options: Vec::new(),
        }
    }

    pub fn option(mut self, option: CommandOption) -> SubCommand {
        self.options.push(option);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub fn options(&self) -> &[CommandOption] {
        &self.options
    }

    pub fn validate(&self) -> Result<()> {
        validate_name(&self.name)?;
        validate_description(&self.description)?;
        validate_options(&self.options)
    }

    fn to_json(&self) -> String {
        let mut out = format!(
            "{{\"name\":{},\"description\":{},\"type\":{}",
            quoted(&self.name),
            quoted(&self.description),
            SUB_COMMAND_TYPE
        );
        if !self.options.is_empty() {
            out.push_str(&format!(",\"options\":{}", options_json(&self.options)));
        }
        out.push('}');
        out
    }
}

/// A subcommand group: a named container of subcommands (1–25 of them;
/// Discord does not allow an empty group or nested groups).
///
/// JSON shape: `{"name":"...","description":"...","type":2,"options":[...]}`
/// where `options` holds the subcommands.
#[derive(Debug, Clone, PartialEq)]
pub struct SubCommandGroup {
    name: String,
    description: String,
    subcommands: Vec<SubCommand>,
}

impl SubCommandGroup {
    pub fn new(name: &str, description: &str) -> SubCommandGroup {
        SubCommandGroup {
            name: name.to_string(),
            description: description.to_string(),
            subcommands: Vec::new(),
        }
    }

    pub fn subcommand(mut self, subcommand: SubCommand) -> SubCommandGroup {
        self.subcommands.push(subcommand);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub fn subcommands(&self) -> &[SubCommand] {
        &self.subcommands
    }

    pub fn validate(&self) -> Result<()> {
        validate_name(&self.name)?;
        validate_description(&self.description)?;
        if self.subcommands.is_empty() {
            return Err(Error::Empty("subcommand group"));
        }
        if self.subcommands.len() > MAX_OPTIONS {
            return Err(Error::TooMany(
                "subcommands in a group",
                MAX_OPTIONS,
                self.subcommands.len(),
            ));
        }
        let names: Vec<&str> = self.subcommands.iter().map(|s| s.name()).collect();
        check_duplicates(&names)?;
        for sub in &self.subcommands {
            sub.validate()?;
        }
        Ok(())
    }

    fn to_json(&self) -> String {
        let parts: Vec<String> = self.subcommands.iter().map(|s| s.to_json()).collect();
        format!(
            "{{\"name\":{},\"description\":{},\"type\":{},\"options\":[{}]}}",
            quoted(&self.name),
            quoted(&self.description),
            SUB_COMMAND_GROUP_TYPE,
            parts.join(",")
        )
    }
}

// ---------------------------------------------------------------------------
// Slash command builder
// ---------------------------------------------------------------------------

/// Builder for a chat-input slash command. Validates on [`Self::build`].
///
/// A command holds either plain options **or** subcommands/groups, never
/// both (Discord rule). At most [`MAX_OPTIONS`] entries at the top level.
#[derive(Debug, Clone, PartialEq)]
pub struct SlashCommandBuilder {
    name: String,
    description: String,
    options: Vec<CommandOption>,
    subcommands: Vec<SubCommand>,
    groups: Vec<SubCommandGroup>,
    dm_permission: Option<bool>,
    default_member_permissions: Option<u64>,
}

impl SlashCommandBuilder {
    pub fn new(name: &str, description: &str) -> SlashCommandBuilder {
        SlashCommandBuilder {
            name: name.to_string(),
            description: description.to_string(),
            options: Vec::new(),
            subcommands: Vec::new(),
            groups: Vec::new(),
            dm_permission: None,
            default_member_permissions: None,
        }
    }

    pub fn option(mut self, option: CommandOption) -> SlashCommandBuilder {
        self.options.push(option);
        self
    }

    pub fn subcommand(mut self, subcommand: SubCommand) -> SlashCommandBuilder {
        self.subcommands.push(subcommand);
        self
    }

    pub fn group(mut self, group: SubCommandGroup) -> SlashCommandBuilder {
        self.groups.push(group);
        self
    }

    /// Whether the command can be used in DMs. Omitted from the payload
    /// unless set (Discord then applies its own default).
    pub fn dm_permission(mut self, allowed: bool) -> SlashCommandBuilder {
        self.dm_permission = Some(allowed);
        self
    }

    /// Default member-permission bitfield required to use the command,
    /// emitted as a JSON string as Discord expects. `0` means only
    /// administrators can use it by default. Omitted unless set.
    pub fn default_member_permissions(mut self, permissions: u64) -> SlashCommandBuilder {
        self.default_member_permissions = Some(permissions);
        self
    }

    /// Validate everything and produce an immutable [`SlashCommand`].
    ///
    /// Contract: valid name/description; options xor subcommands/groups;
    /// ≤25 top-level entries with unique names; every nested option,
    /// subcommand and group valid (including required-before-optional
    /// and choice limits at each level).
    pub fn build(self) -> Result<SlashCommand> {
        validate_name(&self.name)?;
        validate_description(&self.description)?;
        let has_options = !self.options.is_empty();
        let has_subs = !self.subcommands.is_empty() || !self.groups.is_empty();
        if has_options && has_subs {
            return Err(Error::Conflict(
                "a command cannot have both options and subcommands/groups".to_string(),
            ));
        }
        if has_options {
            validate_options(&self.options)?;
        }
        if has_subs {
            let total = self.subcommands.len() + self.groups.len();
            if total > MAX_OPTIONS {
                return Err(Error::TooMany(
                    "subcommands/groups",
                    MAX_OPTIONS,
                    total,
                ));
            }
            let mut names: Vec<&str> = self.subcommands.iter().map(|s| s.name()).collect();
            names.extend(self.groups.iter().map(|g| g.name()));
            check_duplicates(&names)?;
            for sub in &self.subcommands {
                sub.validate()?;
            }
            for group in &self.groups {
                group.validate()?;
            }
        }
        Ok(SlashCommand {
            name: self.name,
            description: self.description,
            options: self.options,
            subcommands: self.subcommands,
            groups: self.groups,
            dm_permission: self.dm_permission,
            default_member_permissions: self.default_member_permissions,
        })
    }

    /// Convenience: validate and serialize in one call.
    pub fn to_json(self) -> Result<String> {
        Ok(self.build()?.to_json())
    }
}

/// A validated slash command, ready to register. Construct only via
/// [`SlashCommandBuilder::build`], so every value is known-valid.
#[derive(Debug, Clone, PartialEq)]
pub struct SlashCommand {
    name: String,
    description: String,
    options: Vec<CommandOption>,
    subcommands: Vec<SubCommand>,
    groups: Vec<SubCommandGroup>,
    dm_permission: Option<bool>,
    default_member_permissions: Option<u64>,
}

impl SlashCommand {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub fn options(&self) -> &[CommandOption] {
        &self.options
    }
    pub fn subcommands(&self) -> &[SubCommand] {
        &self.subcommands
    }
    pub fn groups(&self) -> &[SubCommandGroup] {
        &self.groups
    }
    pub fn dm_permission(&self) -> Option<bool> {
        self.dm_permission
    }
    pub fn default_member_permissions(&self) -> Option<u64> {
        self.default_member_permissions
    }

    /// Registration payload JSON, fixed field order:
    /// `{"name":"...","description":"...","type":1}` plus
    /// `"options":[...]` (plain options, or subcommands then groups)
    /// when non-empty, `"dm_permission":...` when set, and
    /// `"default_member_permissions":"<bitfield>"` when set.
    /// Infallible: the command was validated at build time.
    pub fn to_json(&self) -> String {
        let mut out = format!(
            "{{\"name\":{},\"description\":{},\"type\":{}",
            quoted(&self.name),
            quoted(&self.description),
            CHAT_INPUT_TYPE
        );
        if !self.options.is_empty() {
            out.push_str(&format!(",\"options\":{}", options_json(&self.options)));
        } else if !self.subcommands.is_empty() || !self.groups.is_empty() {
            let mut parts: Vec<String> =
                self.subcommands.iter().map(|s| s.to_json()).collect();
            parts.extend(self.groups.iter().map(|g| g.to_json()));
            out.push_str(&format!(",\"options\":[{}]", parts.join(",")));
        }
        if let Some(dm) = self.dm_permission {
            out.push_str(&format!(",\"dm_permission\":{}", dm));
        }
        if let Some(perms) = self.default_member_permissions {
            out.push_str(&format!(",\"default_member_permissions\":\"{}\"", perms));
        }
        out.push('}');
        out
    }
}

// ---------------------------------------------------------------------------
// Interaction responses (payload strings only — no HTTP)
// ---------------------------------------------------------------------------

/// Pong, the answer to a Discord Ping interaction: `{"type":1}`.
pub fn pong() -> String {
    format!("{{\"type\":{}}}", RESPONSE_PONG)
}

/// Deferred response ("bot is thinking…"), type 5: `{"type":5}`.
/// Follow up later by editing the original interaction response.
pub fn deferred() -> String {
    format!("{{\"type\":{}}}", RESPONSE_DEFERRED)
}

/// Deferred ephemeral response, type 5 with flag 64:
/// `{"type":5,"data":{"flags":64}}`. Only the invoking user sees it.
pub fn deferred_ephemeral() -> String {
    format!(
        "{{\"type\":{},\"data\":{{\"flags\":{}}}}}",
        RESPONSE_DEFERRED, FLAG_EPHEMERAL
    )
}

/// Immediate message response, type 4.
///
/// Contract: content must be 1–[`MAX_CONTENT_LEN`] chars. Shape:
/// `{"type":4,"data":{"content":"..."}}`, with `"flags":64` appended
/// inside `data` when `ephemeral` is true.
pub fn message_response(content: &str, ephemeral: bool) -> Result<String> {
    let len = content.chars().count();
    if len == 0 {
        return Err(Error::EmptyContent);
    }
    if len > MAX_CONTENT_LEN {
        return Err(Error::ContentTooLong(len));
    }
    if ephemeral {
        Ok(format!(
            "{{\"type\":{},\"data\":{{\"content\":{},\"flags\":{}}}}}",
            RESPONSE_MESSAGE,
            quoted(content),
            FLAG_EPHEMERAL
        ))
    } else {
        Ok(format!(
            "{{\"type\":{},\"data\":{{\"content\":{}}}}}",
            RESPONSE_MESSAGE,
            quoted(content)
        ))
    }
}

/// Builder for an autocomplete result, type 8.
///
/// Contract: at most [`MAX_CHOICES`] choices (zero is allowed and means
/// "no suggestions"); each choice name 1–100 chars, string values
/// ≤100 chars, number values finite. Validates on [`Self::build`] /
/// [`Self::to_json`].
///
/// Shape: `{"type":8,"data":{"choices":[{"name":"...","value":...}]}}`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutocompleteBuilder {
    choices: Vec<Choice>,
}

impl AutocompleteBuilder {
    pub fn new() -> AutocompleteBuilder {
        AutocompleteBuilder::default()
    }

    pub fn choice(mut self, name: &str, value: impl Into<ChoiceValue>) -> AutocompleteBuilder {
        self.choices.push(Choice::new(name, value));
        self
    }

    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }

    /// Validate and return the choices.
    pub fn build(self) -> Result<Vec<Choice>> {
        validate_choices(&self.choices)?;
        Ok(self.choices)
    }

    /// Validate and serialize the autocomplete response payload.
    pub fn to_json(self) -> Result<String> {
        validate_choices(&self.choices)?;
        Ok(format!(
            "{{\"type\":{},\"data\":{{\"choices\":{}}}}}",
            RESPONSE_AUTOCOMPLETE,
            choices_json(&self.choices)
        ))
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn many_options(n: usize) -> SlashCommandBuilder {
        let mut b = SlashCommandBuilder::new("many", "Many options");
        for i in 0..n {
            b = b.option(CommandOption::new(
                &format!("opt{}", i),
                "An option",
                OptionType::String,
            ));
        }
        b
    }

    #[test]
    fn exact_json_command_with_options_and_choices() {
        let cmd = SlashCommandBuilder::new("play", "Play a song")
            .option(
                CommandOption::new("query", "Song name or URL", OptionType::String)
                    .required(true),
            )
            .option(
                CommandOption::new("source", "Where to search", OptionType::String)
                    .choice("YouTube", "youtube")
                    .choice("SoundCloud", "soundcloud"),
            )
            .option(CommandOption::new("volume", "Volume", OptionType::Integer))
            .dm_permission(false)
            .default_member_permissions(8)
            .build()
            .unwrap();
        assert_eq!(
            cmd.to_json(),
            "{\"name\":\"play\",\"description\":\"Play a song\",\"type\":1,\
             \"options\":[\
             {\"name\":\"query\",\"description\":\"Song name or URL\",\"type\":3,\"required\":true},\
             {\"name\":\"source\",\"description\":\"Where to search\",\"type\":3,\"choices\":[\
             {\"name\":\"YouTube\",\"value\":\"youtube\"},\
             {\"name\":\"SoundCloud\",\"value\":\"soundcloud\"}]},\
             {\"name\":\"volume\",\"description\":\"Volume\",\"type\":4}],\
             \"dm_permission\":false,\"default_member_permissions\":\"8\"}"
        );
    }

    #[test]
    fn minimal_command_omits_optional_fields() {
        let json = SlashCommandBuilder::new("ping", "Ping the bot")
            .to_json()
            .unwrap();
        assert_eq!(
            json,
            "{\"name\":\"ping\",\"description\":\"Ping the bot\",\"type\":1}"
        );
    }

    #[test]
    fn option_type_codes_match_discord() {
        assert_eq!(OptionType::String.code(), 3);
        assert_eq!(OptionType::Integer.code(), 4);
        assert_eq!(OptionType::Boolean.code(), 5);
        assert_eq!(OptionType::User.code(), 6);
        assert_eq!(OptionType::Channel.code(), 7);
        assert_eq!(OptionType::Role.code(), 8);
        assert_eq!(OptionType::Mentionable.code(), 9);
        assert_eq!(OptionType::Number.code(), 10);
        assert_eq!(OptionType::Attachment.code(), 11);
        assert_eq!(SUB_COMMAND_TYPE, 1);
        assert_eq!(SUB_COMMAND_GROUP_TYPE, 2);
    }

    #[test]
    fn exact_json_subcommand() {
        let cmd = SlashCommandBuilder::new("music", "Music controls")
            .subcommand(
                SubCommand::new("skip", "Skip the current song").option(
                    CommandOption::new("count", "Songs to skip", OptionType::Integer)
                        .required(true),
                ),
            )
            .subcommand(SubCommand::new("stop", "Stop playback"))
            .build()
            .unwrap();
        assert_eq!(
            cmd.to_json(),
            "{\"name\":\"music\",\"description\":\"Music controls\",\"type\":1,\"options\":[\
             {\"name\":\"skip\",\"description\":\"Skip the current song\",\"type\":1,\"options\":[\
             {\"name\":\"count\",\"description\":\"Songs to skip\",\"type\":4,\"required\":true}]},\
             {\"name\":\"stop\",\"description\":\"Stop playback\",\"type\":1}]}"
        );
    }

    #[test]
    fn exact_json_subcommand_group() {
        let cmd = SlashCommandBuilder::new("admin", "Admin tools")
            .group(
                SubCommandGroup::new("user", "Manage users")
                    .subcommand(SubCommand::new("ban", "Ban a user").option(
                        CommandOption::new("target", "User to ban", OptionType::User)
                            .required(true),
                    ))
                    .subcommand(SubCommand::new("kick", "Kick a user")),
            )
            .build()
            .unwrap();
        assert_eq!(
            cmd.to_json(),
            "{\"name\":\"admin\",\"description\":\"Admin tools\",\"type\":1,\"options\":[\
             {\"name\":\"user\",\"description\":\"Manage users\",\"type\":2,\"options\":[\
             {\"name\":\"ban\",\"description\":\"Ban a user\",\"type\":1,\"options\":[\
             {\"name\":\"target\",\"description\":\"User to ban\",\"type\":6,\"required\":true}]},\
             {\"name\":\"kick\",\"description\":\"Kick a user\",\"type\":1}]}]}"
        );
    }

    #[test]
    fn invalid_names_rejected() {
        for bad in [
            "",
            "Play",
            "PLAY",
            "has space",
            "dot.name",
            "bang!",
            "emoji\u{1f600}",
            "caf\u{00e9}",
        ] {
            let err = SlashCommandBuilder::new(bad, "desc").build().unwrap_err();
            assert!(
                matches!(err, Error::InvalidName(_)),
                "name {:?} gave {:?}",
                bad,
                err
            );
        }
        let long = "a".repeat(33);
        assert!(matches!(
            SlashCommandBuilder::new(&long, "desc").build(),
            Err(Error::InvalidName(_))
        ));
        // Invalid option and subcommand names are caught too.
        assert!(SlashCommandBuilder::new("ok", "desc")
            .option(CommandOption::new("Bad", "desc", OptionType::String))
            .build()
            .is_err());
        assert!(SlashCommandBuilder::new("ok", "desc")
            .subcommand(SubCommand::new("Bad Name", "desc"))
            .build()
            .is_err());
    }

    #[test]
    fn valid_name_edges_accepted() {
        for good in ["a", "a1-_b", "123", &"x".repeat(32)] {
            assert!(
                SlashCommandBuilder::new(good, "desc").build().is_ok(),
                "name {:?}",
                good
            );
        }
    }

    #[test]
    fn description_limits_enforced() {
        assert!(matches!(
            SlashCommandBuilder::new("ok", "").build(),
            Err(Error::InvalidDescription(_))
        ));
        assert!(SlashCommandBuilder::new("ok", &"d".repeat(101)).build().is_err());
        assert!(SlashCommandBuilder::new("ok", &"d".repeat(100)).build().is_ok());
        // Counted in chars, not bytes.
        assert!(SlashCommandBuilder::new("ok", &"\u{0905}".repeat(100))
            .build()
            .is_ok());
    }

    #[test]
    fn too_many_options_rejected() {
        assert!(many_options(25).build().is_ok());
        assert_eq!(
            many_options(26).build().unwrap_err(),
            Error::TooMany("options", 25, 26)
        );
        // Same inside a subcommand.
        let mut sub = SubCommand::new("sub", "desc");
        for i in 0..26 {
            sub = sub.option(CommandOption::new(
                &format!("opt{}", i),
                "desc",
                OptionType::String,
            ));
        }
        assert!(SlashCommandBuilder::new("cmd", "desc")
            .subcommand(sub)
            .build()
            .is_err());
    }

    #[test]
    fn too_many_choices_rejected() {
        let mut opt = CommandOption::new("pick", "Pick one", OptionType::Integer);
        for i in 0..26 {
            opt = opt.choice(&format!("c{}", i), i as i64);
        }
        assert_eq!(
            SlashCommandBuilder::new("cmd", "desc")
                .option(opt)
                .build()
                .unwrap_err(),
            Error::TooMany("choices", 25, 26)
        );
        let mut opt = CommandOption::new("pick", "Pick one", OptionType::Integer);
        for i in 0..25 {
            opt = opt.choice(&format!("c{}", i), i as i64);
        }
        assert!(SlashCommandBuilder::new("cmd", "desc").option(opt).build().is_ok());
    }

    #[test]
    fn required_after_optional_rejected() {
        let err = SlashCommandBuilder::new("cmd", "desc")
            .option(CommandOption::new("first", "desc", OptionType::String))
            .option(
                CommandOption::new("second", "desc", OptionType::String).required(true),
            )
            .build()
            .unwrap_err();
        assert_eq!(err, Error::RequiredAfterOptional("second".to_string()));
        // Required-then-optional is fine, also inside subcommands.
        assert!(SlashCommandBuilder::new("cmd", "desc")
            .subcommand(
                SubCommand::new("sub", "desc")
                    .option(
                        CommandOption::new("a", "desc", OptionType::String).required(true),
                    )
                    .option(CommandOption::new("b", "desc", OptionType::String)),
            )
            .build()
            .is_ok());
    }

    #[test]
    fn escaping_quotes_backslash_control_and_unicode() {
        let cmd = SlashCommandBuilder::new("say", "Say \"hi\" \\ now\nnext")
            .option(
                CommandOption::new("text", "Text \u{1f600} \u{0928}\u{092e}\u{0938}\u{094d}\u{0924}\u{0947}", OptionType::String)
                    .choice("Quote \"x\"", "a\"b\\c\td"),
            )
            .build()
            .unwrap();
        let json = cmd.to_json();
        assert!(json.contains("\"description\":\"Say \\\"hi\\\" \\\\ now\\nnext\""));
        // Unicode passes through unescaped as UTF-8.
        assert!(json.contains("Text \u{1f600} \u{0928}\u{092e}\u{0938}\u{094d}\u{0924}\u{0947}"));
        assert!(json.contains(
            "{\"name\":\"Quote \\\"x\\\"\",\"value\":\"a\\\"b\\\\c\\td\"}"
        ));
        assert_eq!(json_escape("\u{01}\u{08}\u{0c}\r"), "\\u0001\\b\\f\\r");
    }

    #[test]
    fn response_payloads_exact() {
        assert_eq!(pong(), "{\"type\":1}");
        assert_eq!(deferred(), "{\"type\":5}");
        assert_eq!(deferred_ephemeral(), "{\"type\":5,\"data\":{\"flags\":64}}");
        assert_eq!(
            message_response("hello", false).unwrap(),
            "{\"type\":4,\"data\":{\"content\":\"hello\"}}"
        );
        assert_eq!(
            message_response("secret \"hi\"", true).unwrap(),
            "{\"type\":4,\"data\":{\"content\":\"secret \\\"hi\\\"\",\"flags\":64}}"
        );
    }

    #[test]
    fn message_response_content_limits() {
        assert_eq!(message_response("", false), Err(Error::EmptyContent));
        assert!(message_response(&"x".repeat(2000), false).is_ok());
        assert_eq!(
            message_response(&"x".repeat(2001), true),
            Err(Error::ContentTooLong(2001))
        );
    }

    #[test]
    fn autocomplete_exact_and_limits() {
        assert_eq!(
            AutocompleteBuilder::new()
                .choice("Apple", "apple")
                .choice("Banana", "banana")
                .to_json()
                .unwrap(),
            "{\"type\":8,\"data\":{\"choices\":[\
             {\"name\":\"Apple\",\"value\":\"apple\"},\
             {\"name\":\"Banana\",\"value\":\"banana\"}]}}"
        );
        assert_eq!(
            AutocompleteBuilder::new().to_json().unwrap(),
            "{\"type\":8,\"data\":{\"choices\":[]}}"
        );
        let mut b = AutocompleteBuilder::new();
        for i in 0..26 {
            b = b.choice(&format!("c{}", i), i as i64);
        }
        assert_eq!(b.to_json().unwrap_err(), Error::TooMany("choices", 25, 26));
    }

    #[test]
    fn choices_rejected_on_unsupported_types_and_mismatch() {
        // Boolean cannot have choices.
        assert!(SlashCommandBuilder::new("cmd", "desc")
            .option(
                CommandOption::new("flag", "desc", OptionType::Boolean).choice("yes", "yes"),
            )
            .build()
            .is_err());
        // String value on an Integer option.
        assert!(SlashCommandBuilder::new("cmd", "desc")
            .option(
                CommandOption::new("n", "desc", OptionType::Integer).choice("one", "one"),
            )
            .build()
            .is_err());
        // Number value on an Integer option.
        assert!(SlashCommandBuilder::new("cmd", "desc")
            .option(CommandOption::new("n", "desc", OptionType::Integer).choice("pi", 3.5))
            .build()
            .is_err());
        // Integer value on a Number option is fine and stays an integer.
        let json = SlashCommandBuilder::new("cmd", "desc")
            .option(
                CommandOption::new("n", "desc", OptionType::Number)
                    .choice("half", 0.5)
                    .choice("two", 2i64),
            )
            .to_json()
            .unwrap();
        assert!(json.contains("\"value\":0.5"));
        assert!(json.contains("\"value\":2}"));
    }

    #[test]
    fn autocomplete_rules() {
        let json = SlashCommandBuilder::new("search", "Search")
            .option(
                CommandOption::new("q", "Query", OptionType::String)
                    .required(true)
                    .autocomplete(true),
            )
            .to_json()
            .unwrap();
        assert!(json.contains("\"required\":true,\"autocomplete\":true"));
        // Choices + autocomplete conflict.
        assert!(SlashCommandBuilder::new("cmd", "desc")
            .option(
                CommandOption::new("q", "desc", OptionType::String)
                    .choice("a", "a")
                    .autocomplete(true),
            )
            .build()
            .is_err());
        // Autocomplete on Boolean rejected.
        assert!(SlashCommandBuilder::new("cmd", "desc")
            .option(CommandOption::new("f", "desc", OptionType::Boolean).autocomplete(true))
            .build()
            .is_err());
    }

    #[test]
    fn mixing_options_and_subcommands_rejected() {
        assert!(matches!(
            SlashCommandBuilder::new("cmd", "desc")
                .option(CommandOption::new("a", "desc", OptionType::String))
                .subcommand(SubCommand::new("sub", "desc"))
                .build(),
            Err(Error::Conflict(_))
        ));
    }

    #[test]
    fn duplicate_names_rejected() {
        assert_eq!(
            SlashCommandBuilder::new("cmd", "desc")
                .option(CommandOption::new("a", "desc", OptionType::String))
                .option(CommandOption::new("a", "desc", OptionType::Integer))
                .build()
                .unwrap_err(),
            Error::DuplicateName("a".to_string())
        );
        // Subcommand vs group share one namespace.
        assert!(SlashCommandBuilder::new("cmd", "desc")
            .subcommand(SubCommand::new("same", "desc"))
            .group(
                SubCommandGroup::new("same", "desc")
                    .subcommand(SubCommand::new("leaf", "desc")),
            )
            .build()
            .is_err());
    }

    #[test]
    fn group_must_be_nonempty_and_capped() {
        assert_eq!(
            SlashCommandBuilder::new("cmd", "desc")
                .group(SubCommandGroup::new("empty", "desc"))
                .build()
                .unwrap_err(),
            Error::Empty("subcommand group")
        );
        let mut group = SubCommandGroup::new("g", "desc");
        for i in 0..26 {
            group = group.subcommand(SubCommand::new(&format!("s{}", i), "desc"));
        }
        assert!(SlashCommandBuilder::new("cmd", "desc")
            .group(group)
            .build()
            .is_err());
    }

    #[test]
    fn choice_field_limits() {
        // Empty / over-long choice name.
        assert!(Choice::new("", "v").validate().is_err());
        assert!(Choice::new(&"n".repeat(101), "v").validate().is_err());
        assert!(Choice::new(&"n".repeat(100), "v").validate().is_ok());
        // Over-long string value.
        assert!(Choice::new("n", "v".repeat(101)).validate().is_err());
        assert!(Choice::new("n", "v".repeat(100)).validate().is_ok());
        // Non-finite numbers never serialize.
        assert!(Choice::new("n", f64::NAN).validate().is_err());
        assert!(Choice::new("n", f64::INFINITY).validate().is_err());
        assert!(AutocompleteBuilder::new().choice("n", f64::NAN).to_json().is_err());
    }

    #[test]
    fn dm_permission_and_permissions_emitted_only_when_set() {
        let json = SlashCommandBuilder::new("mod", "Moderation")
            .dm_permission(true)
            .default_member_permissions(0)
            .to_json()
            .unwrap();
        assert_eq!(
            json,
            "{\"name\":\"mod\",\"description\":\"Moderation\",\"type\":1,\
             \"dm_permission\":true,\"default_member_permissions\":\"0\"}"
        );
        let cmd = SlashCommandBuilder::new("mod", "Moderation").build().unwrap();
        assert_eq!(cmd.dm_permission(), None);
        assert_eq!(cmd.default_member_permissions(), None);
    }

    #[test]
    fn error_messages_are_clear() {
        assert_eq!(
            Error::TooMany("options", 25, 26).to_string(),
            "too many options: limit is 25, got 26"
        );
        assert!(SlashCommandBuilder::new("Bad Name", "desc")
            .build()
            .unwrap_err()
            .to_string()
            .contains("only lowercase letters"));
    }
}
