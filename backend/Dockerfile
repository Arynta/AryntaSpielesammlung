# --- Bauen ---
# Version wie in rust-toolchain.toml
FROM rust:1.96.1-slim-trixie AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
# Abhängigkeiten zuerst mit leerem Programm bauen, damit Docker sie zwischenspeichert
RUN mkdir src && echo 'fn main() {}' > src/main.rs && touch src/lib.rs \
    && cargo build --release --locked \
    && rm -rf src
COPY src ./src
COPY games ./games
COPY i18n ./i18n
# Neuer Zeitstempel, sonst hält cargo die leeren Dateien von oben für aktuell
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

# --- Laufen ---
# Ohne Shell und Paketverwaltung, läuft als Benutzer ohne Sonderrechte
FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /app/target/release/werwolf /usr/local/bin/werwolf
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/werwolf"]
