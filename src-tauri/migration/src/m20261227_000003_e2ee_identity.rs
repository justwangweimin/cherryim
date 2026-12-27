use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(E2eeIdentity::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(E2eeIdentity::Uid)
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(E2eeIdentity::X25519PrivEnc)
                            .text()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(E2eeIdentity::Ed25519PrivEnc)
                            .text()
                            .not_null(),
                    )
                    .col(ColumnDef::new(E2eeIdentity::SpkPrivEnc).text().not_null())
                    .col(ColumnDef::new(E2eeIdentity::SpkId).big_integer().not_null())
                    .col(
                        ColumnDef::new(E2eeIdentity::CreatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(E2eeIdentity::UpdatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(ImMessage::Table)
                    .add_column(ColumnDef::new(ImMessage::E2eeCipher).text())
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(ImMessage::Table)
                    .drop_column(ImMessage::E2eeCipher)
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(Table::drop().table(E2eeIdentity::Table).to_owned())
            .await?;
        Ok(())
    }
}

#[derive(DeriveIden)]
enum E2eeIdentity {
    Table,
    Uid,
    X25519PrivEnc,
    Ed25519PrivEnc,
    SpkPrivEnc,
    SpkId,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum ImMessage {
    Table,
    E2eeCipher,
}
