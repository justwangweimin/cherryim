use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(E2eeGroupEpoch::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(E2eeGroupEpoch::Uid).string().not_null())
                    .col(ColumnDef::new(E2eeGroupEpoch::RoomId).string().not_null())
                    .col(
                        ColumnDef::new(E2eeGroupEpoch::Epoch)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(E2eeGroupEpoch::UpdatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .primary_key(
                        Index::create()
                            .col(E2eeGroupEpoch::Uid)
                            .col(E2eeGroupEpoch::RoomId)
                            .primary(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_table(
                Table::create()
                    .table(E2eeGroupKey::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(E2eeGroupKey::Uid).string().not_null())
                    .col(ColumnDef::new(E2eeGroupKey::RoomId).string().not_null())
                    .col(ColumnDef::new(E2eeGroupKey::Epoch).big_integer().not_null())
                    .col(ColumnDef::new(E2eeGroupKey::SenderUid).string().not_null())
                    .col(ColumnDef::new(E2eeGroupKey::KeyId).string().not_null())
                    .col(ColumnDef::new(E2eeGroupKey::KeyEnc).text().not_null())
                    .col(
                        ColumnDef::new(E2eeGroupKey::UpdatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .primary_key(
                        Index::create()
                            .col(E2eeGroupKey::Uid)
                            .col(E2eeGroupKey::RoomId)
                            .col(E2eeGroupKey::Epoch)
                            .col(E2eeGroupKey::SenderUid)
                            .primary(),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(E2eeGroupKey::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(E2eeGroupEpoch::Table).to_owned())
            .await?;
        Ok(())
    }
}

#[derive(DeriveIden)]
enum E2eeGroupEpoch {
    Table,
    Uid,
    RoomId,
    Epoch,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum E2eeGroupKey {
    Table,
    Uid,
    RoomId,
    Epoch,
    SenderUid,
    KeyId,
    KeyEnc,
    UpdatedAt,
}
