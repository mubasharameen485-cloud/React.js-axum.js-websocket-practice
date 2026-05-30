-- Add migration script here
-- Agar message mein image hogi, toh yahan uski URL aayegi, warna NULL rahega
ALTER TABLE messages ADD COLUMN image_url TEXT;