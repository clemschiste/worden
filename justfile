start:
    export SQLX_OFFLINE=true && cargo run worden

test:
    export SQLX_OFFLINE=true && cargo test

prep:
    cargo sqlx prepare --database-url sqlite://$HOME/.local/share/worden/worden.db

migrate:
    sqlx migrate run --database-url sqlite://$HOME/.local/share/worden/worden.db

