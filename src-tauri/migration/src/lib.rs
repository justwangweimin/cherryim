pub use sea_orm_migration::prelude::*;

mod m20220101_000001_create_table;
mod m20241220_000002_add_token_field;
mod m20241220_000003_add_refresh_token_field;
mod m20250917_000001_update_msg_table;
mod m20250917_000002_add_thumbnail_path;
mod m20261227_000003_e2ee_identity;
mod m20261227_000004_e2ee_session;
mod m20261227_000005_e2ee_safety;
mod m20261227_000006_lifecycle;
mod m20261228_000001_group_e2ee;
mod m20261228_000002_privacy_vault;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20220101_000001_create_table::Migration),
            Box::new(m20241220_000002_add_token_field::Migration),
            Box::new(m20241220_000003_add_refresh_token_field::Migration),
            Box::new(m20250917_000001_update_msg_table::Migration),
            Box::new(m20250917_000002_add_thumbnail_path::Migration),
            Box::new(m20261227_000003_e2ee_identity::Migration),
            Box::new(m20261227_000004_e2ee_session::Migration),
            Box::new(m20261227_000005_e2ee_safety::Migration),
            Box::new(m20261227_000006_lifecycle::Migration),
            Box::new(m20261228_000001_group_e2ee::Migration),
            Box::new(m20261228_000002_privacy_vault::Migration),
        ]
    }
}
