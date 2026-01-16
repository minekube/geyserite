//! Extension command support
//!
//! Ported from: org/geysermc/geyser/extension/command/GeyserExtensionCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/command/GeyserExtensionCommand.java

use crate::command::{CommandInfo, geyser_command::TriState};
use crate::session::GeyserSession;

/// Base class for extension commands
pub struct GeyserExtensionCommand {
    extension: Extension,
    root_command: String,
    base: CommandInfo,
}

impl GeyserExtensionCommand {
    /// Creates a new extension command
    ///
    /// # Arguments
    /// * `extension` - The extension this command belongs to
    /// * `name` - Command name
    /// * `description` - Command description
    /// * `permission` - Permission node
    /// * `permission_default` - Default permission value
    /// * `player_only` - Whether command requires a player
    /// * `bedrock_only` - Whether command is bedrock-only
    pub fn new(
        extension: Extension,
        name: String,
        description: String,
        permission: String,
        permission_default: Option<TriState>,
        player_only: bool,
        bedrock_only: bool,
    ) -> Self {
        let root_command = extension.root_command().to_string();

        if root_command.is_empty() {
            panic!("rootCommand of extension {} may not be blank", extension.name());
        }

        Self {
            extension,
            root_command: root_command.clone(),
            base: CommandInfo {
                name,
                description,
                permission,
                permission_default,
                player_only,
                bedrock_only,
                aliases: Vec::new(),
            },
        }
    }

    /// Returns the extension this command belongs to
    pub fn extension(&self) -> &Extension {
        &self.extension
    }

    /// Returns the root command string
    pub fn root_command(&self) -> &str {
        &self.root_command
    }
}

/// Builder for extension commands
pub struct GeyserExtensionCommandBuilder<T> {
    extension: Extension,
    source_type: Option<std::any::TypeId>,
    name: Option<String>,
    description: String,
    permission: String,
    permission_default: Option<TriState>,
    aliases: Option<Vec<String>>,
    suggested_op_only: bool,
    player_only: bool,
    bedrock_only: bool,
    executor: Option<Box<dyn CommandExecutor<T>>>,
    _phantom: std::marker::PhantomData<T>,
}

impl<T> GeyserExtensionCommandBuilder<T> {
    /// Creates a new command builder
    ///
    /// # Arguments
    /// * `extension` - The extension
    pub fn new(extension: Extension) -> Self {
        Self {
            extension,
            source_type: None,
            name: None,
            description: String::new(),
            permission: String::new(),
            permission_default: None,
            aliases: None,
            suggested_op_only: false,
            player_only: false,
            bedrock_only: false,
            executor: None,
            _phantom: std::marker::PhantomData,
        }
    }

    /// Sets the source type
    pub fn source(mut self, source_type: std::any::TypeId) -> Self {
        self.source_type = Some(source_type);
        self
    }

    /// Sets the command name
    pub fn name(mut self, name: String) -> Self {
        self.name = Some(name);
        self
    }

    /// Sets the description
    pub fn description(mut self, description: String) -> Self {
        self.description = description;
        self
    }

    /// Sets the permission
    pub fn permission(mut self, permission: String) -> Self {
        self.permission = permission;
        self
    }

    /// Sets the permission with default value
    pub fn permission_with_default(mut self, permission: String, default_value: TriState) -> Self {
        self.permission = permission;
        self.permission_default = Some(default_value);
        self
    }

    /// Sets the aliases
    pub fn aliases(mut self, aliases: Vec<String>) -> Self {
        self.aliases = Some(aliases);
        self
    }

    /// Sets whether command is suggested op-only (deprecated)
    #[deprecated]
    pub fn suggested_op_only(mut self, suggested_op_only: bool) -> Self {
        self.suggested_op_only = suggested_op_only;
        if suggested_op_only {
            self.permission_default = Some(TriState::NotSet);
        }
        self
    }

    /// Sets whether command is executable on console (deprecated)
    #[deprecated]
    pub fn executable_on_console(mut self, executable_on_console: bool) -> Self {
        self.player_only = !executable_on_console;
        self
    }

    /// Sets whether command is player-only
    pub fn player_only(mut self, player_only: bool) -> Self {
        self.player_only = player_only;
        self
    }

    /// Sets whether command is bedrock-only
    pub fn bedrock_only(mut self, bedrock_only: bool) -> Self {
        self.bedrock_only = bedrock_only;
        self
    }

    /// Sets the command executor
    pub fn executor(mut self, executor: Box<dyn CommandExecutor<T>>) -> Self {
        self.executor = Some(executor);
        self
    }

    /// Builds the extension command
    pub fn build(self) -> GeyserExtensionCommand {
        let name = self.name.expect("name was not provided for a command");
        let _source_type = self.source_type.expect("Source type was not defined");
        let _executor = self.executor.expect("Command executor was not defined");

        GeyserExtensionCommand::new(
            self.extension,
            name,
            self.description,
            self.permission,
            self.permission_default,
            self.player_only,
            self.bedrock_only,
        )
    }
}

/// Command executor trait
pub trait CommandExecutor<T> {
    /// Executes the command
    ///
    /// # Arguments
    /// * `source` - Command source
    /// * `command` - The command
    /// * `args` - Command arguments
    fn execute(&self, source: &T, command: &GeyserExtensionCommand, args: &[&str]);
}

/// Placeholder for Extension
#[derive(Clone)]
pub struct Extension;

impl Extension {
    pub fn name(&self) -> &str {
        "unknown"
    }

    pub fn root_command(&self) -> &str {
        "geyser"
    }
}
