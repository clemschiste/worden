start:
    export SQLX_OFFLINE=true && cargo run --bin setup && cargo run --bin worden

test:
    export SQLX_OFFLINE=true && cargo test

prep:
    cargo sqlx prepare --database-url sqlite://./data/app.db

migrate:
    sqlx migrate run --database-url sqlite://./data/app.db

