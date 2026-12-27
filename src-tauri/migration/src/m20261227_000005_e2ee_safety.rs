use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(E2eeSession::Table)
                    .add_column(
                        ColumnDef::new(E2eeSession::PeerIk)
                            .string_len(128)
                            .not_null()
                            .default(""),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_table(
                Table::create()
                    .table(E2eeVerified::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(E2eeVerified::Uid).string().not_null())
                    .col(ColumnDef::new(E2eeVerified::PeerUid).string().not_null())
                    .col(ColumnDef::new(E2eeVerified::Code).string_len(16).not_null())
                    .col(ColumnDef::new(E2eeVerified::Verified).boolean().not_null())
                    .col(
                        ColumnDef::new(E2eeVerified::UpdatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .primary_key(
                        Index::create()
                            .col(E2eeVerified::Uid)
                            .col(E2eeVerified::PeerUid)
                            .primary(),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(E2eeVerified::Table).to_owned())
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(E2eeSession::Table)
                    .drop_column(E2eeSession::PeerIk)
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}

#[derive(DeriveIden)]
enum E2eeSession {
    Table,
    PeerIk,
}

#[derive(DeriveIden)]
enum E2eeVerified {
    Table,
    Uid,
    PeerUid,
    Code,
    Verified,
    UpdatedAt,
}
