-- Chat-Inhalte liegen verschlüsselt in der Datenbank (AES-GCM, Base64), daher breitere Spalten.
ALTER TABLE chat MODIFY name VARCHAR(512) NOT NULL, MODIFY text TEXT NOT NULL;
