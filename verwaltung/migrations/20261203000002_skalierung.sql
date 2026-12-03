-- Skalierung (G1e F): Stand-Zähler, damit Instanzen fremde Schreibvorgänge bemerken,
-- und Leader-Lease für Hintergrundjobs. Zeiten in Unix-Sekunden (UTC).
CREATE TABLE IF NOT EXISTS stand (
    id TINYINT NOT NULL PRIMARY KEY,
    wert BIGINT NOT NULL
);
INSERT IGNORE INTO stand (id, wert) VALUES (1, 0);

CREATE TABLE IF NOT EXISTS fuehrung (
    name VARCHAR(32) NOT NULL PRIMARY KEY,
    instanz VARCHAR(64) NOT NULL,
    bis BIGINT NOT NULL
);
