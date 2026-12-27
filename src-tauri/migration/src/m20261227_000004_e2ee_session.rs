use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(E2eeOpk::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(E2eeOpk::Uid).string().not_null())
                    .col(ColumnDef::new(E2eeOpk::OpkId).big_integer().not_null())
                    .col(ColumnDef::new(E2eeOpk::PrivEnc).text().not_null())
                    .col(ColumnDef::new(E2eeOpk::CreatedAt).big_integer().not_null())
                    .primary_key(
                        Index::create()
                            .col(E2eeOpk::Uid)
                            .col(E2eeOpk::OpkId)
                            .primary(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_table(
                Table::create()
                    .table(E2eeSession::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(E2eeSession::Uid).string().not_null())
                    .col(ColumnDef::new(E2eeSession::PeerUid).string().not_null())
                    .col(ColumnDef::new(E2eeSession::StateEnc).text().not_null())
                    .col(
                        ColumnDef::new(E2eeSession::UpdatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .primary_key(
                        Index::create()
                            .col(E2eeSession::Uid)
                            .col(E2eeSession::PeerUid)
                            .primary(),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(E2eeSession::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(E2eeOpk::Table).to_owned())
            .await?;
        Ok(())
    }
}

#[derive(DeriveIden)]
enum E2eeOpk {
    Table,
    Uid,
    OpkId,
    PrivEnc,
    CreatedAt,
}

#[derive(DeriveIden)]
enum E2eeSession {
    Table,
    Uid,
    PeerUid,
    StateEnc,
    UpdatedAt,
}
