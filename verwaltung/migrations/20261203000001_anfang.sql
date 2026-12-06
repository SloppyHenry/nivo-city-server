-- Datensätze als JSON je Art (Konten, Sitzungen, Codes, Verwalter, Einladungen,
-- Einstellungen, Statistik). Der Dienst hält alles im Speicher und schreibt durch.
CREATE TABLE IF NOT EXISTS saetze (
    art VARCHAR(32) NOT NULL,
    id VARCHAR(160) NOT NULL,
    daten LONGTEXT NOT NULL,
    PRIMARY KEY (art, id)
) CHARACTER SET utf8mb4;

CREATE TABLE IF NOT EXISTS protokoll (
    nr BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    zeit BIGINT NOT NULL,
    art VARCHAR(16) NOT NULL,
    text VARCHAR(600) NOT NULL,
    konto VARCHAR(40) NOT NULL,
    INDEX protokoll_zeit (zeit)
) CHARACTER SET utf8mb4;

CREATE TABLE IF NOT EXISTS chat (
    id BIGINT NOT NULL PRIMARY KEY,
    zeit BIGINT NOT NULL,
    konto VARCHAR(40) NOT NULL,
    name VARCHAR(60) NOT NULL,
    text VARCHAR(300) NOT NULL,
    INDEX chat_zeit (zeit)
) CHARACTER SET utf8mb4;
