//! Tests for `core/src/install/serviced.rs` (module `tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `tests`; `super` is the parent module.

// ss[related philosophy.structural-hierarchy]
use super::*;

#[test]
// ss[verify platform.executor-features]
fn test_systemd_builder_new() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string());
    assert_eq!(builder.service_name, "test_service");
    assert_eq!(builder.service_user, "test_user");
    assert_eq!(builder.service_file_default_folder, "/etc/systemd/system");
    assert_eq!(builder.service_executable_folder, "/usr/local/bin");
}

#[test]
// ss[verify platform.executor-features]
fn test_systemd_builder_with_secret() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string())
        .with_secret("secret_name".to_string(), "path/to/secret".to_string());
    assert_eq!(builder.secrets.len(), 1);
    assert_eq!(builder.secrets[0], "secret_name:/path/to/secret");
}

#[test]
// ss[verify platform.executor-features]
fn test_systemd_builder_with_on_boot() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string())
        .with_on_boot(false);
    assert!(!builder.on_boot);
}

#[test]
// ss[verify platform.executor-features]
fn test_systemd_builder_with_description() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string())
        .with_description("A test service".to_string());
    assert_eq!(builder.description, "A test service");
}

#[test]
// ss[verify platform.executor-features]
fn test_systemd_builder_with_after() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string())
        .with_after("network-online.target".to_string());
    assert_eq!(builder.after, "network-online.target");
}

#[test]
// ss[verify platform.executor-features]
fn test_systemd_builder_with_wanted_by() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string())
        .with_wanted_by("default.target".to_string());
    assert_eq!(builder.wanted_by, "default.target");
}

#[test]
// ss[verify platform.executor-features]
fn test_systemd_builder_with_restart() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string())
        .with_restart("on-failure".to_string());
    assert_eq!(builder.restart, "on-failure");
}

#[test]
// ss[verify platform.executor-features]
fn test_systemd_builder_with_service_user() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string())
        .with_service_user("new_user".to_string());
    assert_eq!(builder.service_user, "new_user");
}

#[test]
// ss[verify platform.executor-features]
fn test_systemd_builder_with_service_name() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string())
        .with_service_name("new_service".to_string());
    assert_eq!(builder.service_name, "new_service");
}

#[test]
// ss[verify platform.executor-features]
fn test_systemd_builder_with_service_file_default_folder() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string())
        .with_service_file_default_folder("/custom/systemd".to_string());
    assert_eq!(builder.service_file_default_folder, "/custom/systemd");
}

#[test]
// ss[verify platform.executor-features]
fn test_systemd_builder_with_service_executable_folder() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string())
        .with_service_executable_folder("/custom/bin".to_string());
    assert_eq!(builder.service_executable_folder, "/custom/bin");
}

#[test]
// ss[verify platform.executor-features]
fn test_systemd_service_manager_creation() {
    let builder = SystemdBuilder::new("test_service".to_string(), "test_user".to_string());
    let manager = builder.build();
    assert_eq!(manager.service_name, "test_service");
    assert_eq!(manager.service_user, "test_user");
    assert_eq!(
        manager.service_file_name,
        "/etc/systemd/system/test_service.service"
    );
    assert_eq!(manager.service_executable, "/usr/local/bin/test_service");
}

#[test]
// ss[verify platform.executor-features]
fn process_systemd_commands_none_returns_false() {
    assert!(!SystemdBuilder::process_systemd_commands(
        SystemdCommand::None,
        "steady_test",
        "nobody",
    ));
}

#[test]
// ss[verify platform.executor-features]
fn create_service_file_writes_unit_with_secrets() {
    let dir = tempfile::tempdir().expect("tempdir");
    let manager = SystemdBuilder::new("phase7_svc".into(), "phase7_user".into())
        .with_service_file_default_folder(dir.path().to_string_lossy().into_owned())
        .with_secret("api_key".into(), "/etc/phase7/secret".into())
        .build();
    manager
        .create_service_file("/usr/local/bin/phase7_svc --beats 3".into())
        .expect("write unit file");
    let content = std::fs::read_to_string(&manager.service_file_name).expect("read unit");
    assert!(content.contains("LoadCredential=api_key://etc/phase7/secret"));
    assert!(content.contains("ExecStart=/usr/local/bin/phase7_svc --beats 3"));
    assert!(content.contains("User=phase7_user"));
}

#[test]
// ss[verify platform.executor-features]
fn process_systemd_commands_install_and_uninstall_return_true() {
    assert!(SystemdBuilder::process_systemd_commands(
        SystemdCommand::Install,
        "steady_test_nonexistent",
        "nobody",
    ));
    assert!(SystemdBuilder::process_systemd_commands(
        SystemdCommand::Uninstall,
        "steady_test_nonexistent",
        "nobody",
    ));
}

#[test]
// ss[verify platform.executor-features]
fn create_service_file_without_secrets_includes_directives() {
    let dir = tempfile::tempdir().expect("tempdir");
    let manager = SystemdBuilder::new("plain_svc".into(), "plain_user".into())
        .with_service_file_default_folder(dir.path().to_string_lossy().into_owned())
        .with_description("Plain service".into())
        .with_after("network-online.target".into())
        .with_restart("on-failure".into())
        .with_wanted_by("default.target".into())
        .build();
    manager
        .create_service_file("/usr/local/bin/plain_svc".into())
        .expect("write unit file");
    let content = std::fs::read_to_string(&manager.service_file_name).expect("read unit");
    assert!(!content.contains("LoadCredential="));
    assert!(content.contains("Description=Plain service"));
    assert!(content.contains("After=network-online.target"));
    assert!(content.contains("Restart=on-failure"));
    assert!(content.contains("WantedBy=default.target"));
}
