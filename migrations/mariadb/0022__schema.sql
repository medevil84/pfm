-- PFM - MariaDB schema, equivalent to the SQLite migrations 0001 to 0022.
--
-- MariaDB has its own migration directory because the SQLite files cannot run
-- there (reserved words, TEXT in unique keys, over-long defaults) and cannot be
-- edited either: sqlx refuses to start when the checksum of an applied
-- migration changes. From 0023 on, every migration goes in BOTH directories
-- under the same number (tests/migrations.rs checks it).
--
-- * `utf8mb4_nopad_bin` compares like SQLite does: case, accents and trailing
--   spaces are significant.
-- * Column sizes follow the limits enforced by the application. SQLite ignores
--   VARCHAR(n), MariaDB refuses what does not fit.

CREATE TABLE schema_meta (
    `key`      VARCHAR(64)  NOT NULL PRIMARY KEY,
    value      VARCHAR(255) NOT NULL,
    updated_at TIMESTAMP    NOT NULL DEFAULT CURRENT_TIMESTAMP
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;
INSERT INTO schema_meta (`key`, value) VALUES ('bootstrap', '0001');

CREATE TABLE setup_state (
    `key`      VARCHAR(32) NOT NULL PRIMARY KEY,
    value      VARCHAR(64) NOT NULL,
    updated_at VARCHAR(64) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE users (
    id               VARCHAR(64)  NOT NULL PRIMARY KEY,
    username         VARCHAR(64)  NOT NULL,
    email            VARCHAR(255) NOT NULL,
    password_hash    VARCHAR(255) NOT NULL,
    role             VARCHAR(16)  NOT NULL DEFAULT 'user',
    active           INTEGER      NOT NULL DEFAULT 1,
    locale           VARCHAR(16)  NOT NULL DEFAULT 'it',
    default_currency VARCHAR(8)   NOT NULL DEFAULT 'EUR',
    last_seen_at     VARCHAR(64)  NULL,
    created_at       VARCHAR(64)  NOT NULL,
    UNIQUE KEY idx_users_username (username),
    UNIQUE KEY idx_users_email (email)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE user_prefs (
    user_id          VARCHAR(64) NOT NULL PRIMARY KEY,
    theme            VARCHAR(16) NOT NULL DEFAULT 'system',
    show_sign        INTEGER     NOT NULL DEFAULT 1,
    privacy          INTEGER     NOT NULL DEFAULT 0,
    show_m_saldo     INTEGER     NOT NULL DEFAULT 0,
    empty_days       INTEGER     NOT NULL DEFAULT 0,
    show_future      INTEGER     NOT NULL DEFAULT 1,
    rows_above       INTEGER     NOT NULL DEFAULT 2,
    rows_below       INTEGER     NOT NULL DEFAULT 8,
    rows_step        INTEGER     NOT NULL DEFAULT 1,
    holiday_calendar VARCHAR(16) NOT NULL DEFAULT 'it',
    color_pos        VARCHAR(7)  NOT NULL DEFAULT '',
    color_neg        VARCHAR(7)  NOT NULL DEFAULT '',
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE audit_log (
    id                      VARCHAR(64) NOT NULL PRIMARY KEY,
    actor_user_id           VARCHAR(64) NULL,
    impersonated_as_user_id VARCHAR(64) NULL,
    action                  VARCHAR(64) NOT NULL,
    entity                  VARCHAR(64) NULL,
    entity_id               VARCHAR(64) NULL,
    ip                      VARCHAR(64) NULL,
    user_agent              TEXT        NULL,
    at                      VARCHAR(64) NOT NULL,
    KEY idx_audit_log_actor_at (actor_user_id, at),
    KEY idx_audit_log_at (at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE accounts (
    id                  VARCHAR(64)   NOT NULL PRIMARY KEY,
    owner_id            VARCHAR(64)   NOT NULL,
    name                VARCHAR(128)  NOT NULL,
    kind                VARCHAR(16)   NOT NULL,
    icon                VARCHAR(40)   NOT NULL DEFAULT 'bi-wallet2',
    note                VARCHAR(1024) NULL,
    iban                VARCHAR(64)   NULL,
    currency            VARCHAR(8)    NOT NULL DEFAULT 'EUR',
    start_date          VARCHAR(16)   NOT NULL,
    start_balance_cents BIGINT        NOT NULL DEFAULT 0,
    limit_cents         BIGINT        NULL,
    charge_day          INTEGER       NULL,
    primary_account_id  VARCHAR(64)   NULL,
    rate_pct_bps        INTEGER       NULL,
    goal_cents          BIGINT        NULL,
    min_balance_cents   BIGINT        NULL,
    active              INTEGER       NOT NULL DEFAULT 1,
    created_at          VARCHAR(64)   NOT NULL,
    sort_order          INTEGER       NOT NULL DEFAULT 0,
    last_settled_date   VARCHAR(16)   NOT NULL DEFAULT '1900-01-01',
    closing_day         INTEGER       NULL,
    KEY idx_accounts_owner (owner_id),
    KEY idx_accounts_kind (kind),
    FOREIGN KEY (owner_id) REFERENCES users (id) ON DELETE CASCADE,
    FOREIGN KEY (primary_account_id) REFERENCES accounts (id) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE account_shares (
    id         VARCHAR(64) NOT NULL PRIMARY KEY,
    account_id VARCHAR(64) NOT NULL,
    user_id    VARCHAR(64) NOT NULL,
    level      VARCHAR(8)  NOT NULL DEFAULT 'read',
    created_at VARCHAR(64) NOT NULL,
    UNIQUE KEY idx_account_shares_unique (account_id, user_id),
    KEY idx_account_shares_user (user_id),
    FOREIGN KEY (account_id) REFERENCES accounts (id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE categories (
    id           VARCHAR(64)  NOT NULL PRIMARY KEY,
    `key`        VARCHAR(255) NOT NULL,
    name         VARCHAR(128) NOT NULL,
    emoji        VARCHAR(16)  NOT NULL DEFAULT '✳️',
    kind         VARCHAR(8)   NOT NULL,
    budget_cents BIGINT       NULL,
    is_fallback  INTEGER      NOT NULL DEFAULT 0,
    created_at   VARCHAR(64)  NOT NULL,
    owner_id     VARCHAR(64)  NULL,
    UNIQUE KEY idx_categories_key (`key`),
    KEY idx_categories_owner (owner_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;
INSERT INTO categories (id, `key`, name, emoji, kind, budget_cents, is_fallback, created_at)
VALUES ('cat-fallback-out', 'varie', 'Varie', '✳️', 'out', NULL, 1, '1970-01-01T00:00:00Z');
INSERT INTO categories (id, `key`, name, emoji, kind, budget_cents, is_fallback, created_at)
VALUES ('cat-fallback-in', 'altre-entrate', 'Altre entrate', '✳️', 'in', NULL, 1, '1970-01-01T00:00:00Z');

CREATE TABLE transactions (
    id          VARCHAR(64)   NOT NULL PRIMARY KEY,
    client_id   VARCHAR(128)  NOT NULL,
    account_id  VARCHAR(64)   NOT NULL,
    date        VARCHAR(16)   NOT NULL,
    cents       BIGINT        NOT NULL,
    description VARCHAR(512)  NULL,
    category_id VARCHAR(64)   NULL,
    note        VARCHAR(1024) NULL,
    pair_id     VARCHAR(128)  NULL,
    rec_id      VARCHAR(64)   NULL,
    rule_id     VARCHAR(64)   NULL,
    override    INTEGER       NULL,
    computed    INTEGER       NULL,
    vacct_id    VARCHAR(64)   NULL,
    import_hash VARCHAR(64)   NULL,
    created_by  VARCHAR(64)   NOT NULL,
    created_at  VARCHAR(64)   NOT NULL,
    updated_at  VARCHAR(64)   NOT NULL,
    UNIQUE KEY idx_transactions_client_id (client_id),
    KEY idx_transactions_account_date (account_id, date, id),
    KEY idx_transactions_pair (pair_id),
    KEY idx_transactions_rec (rec_id),
    KEY idx_transactions_category (category_id),
    KEY idx_transactions_date (date),
    FOREIGN KEY (account_id) REFERENCES accounts (id) ON DELETE CASCADE,
    FOREIGN KEY (category_id) REFERENCES categories (id) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE recurrences (
    id                   VARCHAR(64)   NOT NULL PRIMARY KEY,
    owner_id             VARCHAR(64)   NOT NULL,
    description          VARCHAR(512)  NOT NULL,
    category_id          VARCHAR(64)   NOT NULL,
    kind                 VARCHAR(8)    NOT NULL CHECK (kind IN ('out','in')),
    amount_cents         BIGINT        NOT NULL,
    account_id           VARCHAR(64)   NOT NULL,
    pattern              VARCHAR(512)  NOT NULL,
    weekend              VARCHAR(32)   NOT NULL,
    first_date           VARCHAR(16)   NOT NULL,
    end_type             VARCHAR(16)   NOT NULL,
    end_date             VARCHAR(16)   NULL,
    end_count            INTEGER       NULL,
    mode                 VARCHAR(16)   NOT NULL CHECK (mode IN ('fixed','avg')),
    avg_n                INTEGER       NOT NULL DEFAULT 0,
    active               INTEGER       NOT NULL DEFAULT 1,
    note                 VARCHAR(1024) NOT NULL DEFAULT '',
    created_at           VARCHAR(64)   NOT NULL,
    updated_at           VARCHAR(64)   NOT NULL,
    linked_account_id    VARCHAR(64)   NULL,
    linked_category_id   VARCHAR(64)   NULL,
    materialized_through VARCHAR(16)   NULL,
    KEY idx_recurrences_owner (owner_id),
    KEY idx_recurrences_account (account_id),
    FOREIGN KEY (owner_id) REFERENCES users (id) ON DELETE CASCADE,
    FOREIGN KEY (category_id) REFERENCES categories (id) ON DELETE CASCADE,
    FOREIGN KEY (account_id) REFERENCES accounts (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE recurrence_overrides (
    id           VARCHAR(64)  NOT NULL PRIMARY KEY,
    rec_id       VARCHAR(64)  NOT NULL,
    date         VARCHAR(16)  NOT NULL,
    amount_cents BIGINT       NOT NULL,
    description  VARCHAR(512) NULL,
    created_at   VARCHAR(64)  NOT NULL,
    UNIQUE KEY idx_recurrence_overrides_date (rec_id, date),
    FOREIGN KEY (rec_id) REFERENCES recurrences (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE account_rules (
    id               VARCHAR(64)  NOT NULL PRIMARY KEY,
    account_id       VARCHAR(64)  NOT NULL,
    name             VARCHAR(128) NOT NULL,
    category_id      VARCHAR(64)  NOT NULL,
    calc_type        VARCHAR(32)  NOT NULL CHECK (calc_type IN ('fixed','pct_avg_balance','pct_end_balance')),
    value            BIGINT       NOT NULL,
    is_annual        INTEGER      NOT NULL DEFAULT 0,
    annual_cap_cents BIGINT       NULL,
    cadence          VARCHAR(16)  NOT NULL CHECK (cadence IN ('monthly','bimonthly','quarterly','semiannual','annual')),
    charge_day       INTEGER      NOT NULL,
    charge_month     INTEGER      NULL,
    cond_base        VARCHAR(16)  NOT NULL CHECK (cond_base IN ('always','avg_balance','end_balance','total_out','total_in','tx_count')),
    cond_op          VARCHAR(4)   NULL CHECK (cond_op IS NULL OR cond_op IN ('>','>=','<','<=')),
    cond_threshold   BIGINT       NULL,
    active           INTEGER      NOT NULL DEFAULT 1,
    created_at       VARCHAR(64)  NOT NULL,
    updated_at       VARCHAR(64)  NOT NULL,
    prorata_days     INTEGER      NOT NULL DEFAULT 0,
    KEY idx_account_rules_account (account_id),
    FOREIGN KEY (account_id) REFERENCES accounts (id) ON DELETE CASCADE,
    FOREIGN KEY (category_id) REFERENCES categories (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE import_profiles (
    id          VARCHAR(64)  NOT NULL PRIMARY KEY,
    account_id  VARCHAR(64)  NOT NULL,
    bank_name   VARCHAR(128) NOT NULL,
    delimiter   VARCHAR(4)   NOT NULL DEFAULT ';',
    date_format VARCHAR(8)   NOT NULL DEFAULT 'dmy',
    decimal_sep VARCHAR(8)   NOT NULL DEFAULT ',',
    col_map     TEXT         NULL,
    auto_cat    INTEGER      NOT NULL DEFAULT 0,
    skip_dup    INTEGER      NOT NULL DEFAULT 0,
    created_at  VARCHAR(64)  NOT NULL,
    KEY idx_import_profiles_bank (account_id, bank_name),
    FOREIGN KEY (account_id) REFERENCES accounts (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE tags (
    id          VARCHAR(64)  NOT NULL PRIMARY KEY,
    label       VARCHAR(64)  NOT NULL,
    description VARCHAR(500) NOT NULL DEFAULT '',
    color       VARCHAR(16)  NOT NULL DEFAULT '',
    created_at  VARCHAR(64)  NOT NULL,
    owner_id    VARCHAR(64)  NULL,
    UNIQUE KEY idx_tags_owner_label (owner_id, label)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE transaction_tags (
    transaction_id VARCHAR(64) NOT NULL,
    tag_id         VARCHAR(64) NOT NULL,
    PRIMARY KEY (transaction_id, tag_id),
    KEY idx_transaction_tags_tag (tag_id),
    FOREIGN KEY (transaction_id) REFERENCES transactions (id) ON DELETE CASCADE,
    FOREIGN KEY (tag_id) REFERENCES tags (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE holiday_calendars (
    code       VARCHAR(16)  NOT NULL PRIMARY KEY,
    name       VARCHAR(100) NOT NULL,
    created_at VARCHAR(64)  NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

CREATE TABLE holiday_rules (
    id            VARCHAR(64)  NOT NULL PRIMARY KEY,
    calendar_code VARCHAR(16)  NOT NULL,
    sort_order    INTEGER      NOT NULL,
    label         VARCHAR(100) NOT NULL,
    kind          VARCHAR(16)  NOT NULL,
    month         INTEGER      NULL,
    day           INTEGER      NULL,
    offset_days   INTEGER      NULL,
    weekday       INTEGER      NULL,
    nth           INTEGER      NULL,
    observance    VARCHAR(16)  NULL,
    on_date       VARCHAR(10)  NULL,
    KEY idx_holiday_rules_calendar (calendar_code, sort_order),
    FOREIGN KEY (calendar_code) REFERENCES holiday_calendars (code) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_nopad_bin;

INSERT INTO holiday_calendars (code, name, created_at) VALUES ('none', 'Nessuno (solo sabato e domenica)', '2026-01-01T00:00:00Z');
INSERT INTO holiday_calendars (code, name, created_at) VALUES ('it', 'Italia', '2026-01-01T00:00:00Z');
INSERT INTO holiday_calendars (code, name, created_at) VALUES ('de', 'Germania', '2026-01-01T00:00:00Z');
INSERT INTO holiday_calendars (code, name, created_at) VALUES ('fr', 'Francia', '2026-01-01T00:00:00Z');
INSERT INTO holiday_calendars (code, name, created_at) VALUES ('es', 'Spagna', '2026-01-01T00:00:00Z');
INSERT INTO holiday_calendars (code, name, created_at) VALUES ('gb', 'Regno Unito (Inghilterra e Galles)', '2026-01-01T00:00:00Z');
INSERT INTO holiday_calendars (code, name, created_at) VALUES ('us', 'Stati Uniti (federali)', '2026-01-01T00:00:00Z');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-it-01', 'it', 1, 'Capodanno', 'fixed', 1, 1, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-it-02', 'it', 2, 'Epifania', 'fixed', 1, 6, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, offset_days) VALUES ('seed-it-03', 'it', 3, 'Lunedì dell''Angelo', 'easter', 1);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-it-04', 'it', 4, 'Festa della Liberazione', 'fixed', 4, 25, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-it-05', 'it', 5, 'Festa del Lavoro', 'fixed', 5, 1, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-it-06', 'it', 6, 'Festa della Repubblica', 'fixed', 6, 2, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-it-07', 'it', 7, 'Ferragosto', 'fixed', 8, 15, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-it-08', 'it', 8, 'Ognissanti', 'fixed', 11, 1, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-it-09', 'it', 9, 'Immacolata Concezione', 'fixed', 12, 8, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-it-10', 'it', 10, 'Natale', 'fixed', 12, 25, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-it-11', 'it', 11, 'Santo Stefano', 'fixed', 12, 26, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-de-01', 'de', 1, 'Neujahr', 'fixed', 1, 1, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, offset_days) VALUES ('seed-de-02', 'de', 2, 'Karfreitag', 'easter', -2);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, offset_days) VALUES ('seed-de-03', 'de', 3, 'Ostermontag', 'easter', 1);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-de-04', 'de', 4, 'Tag der Arbeit', 'fixed', 5, 1, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, offset_days) VALUES ('seed-de-05', 'de', 5, 'Christi Himmelfahrt', 'easter', 39);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, offset_days) VALUES ('seed-de-06', 'de', 6, 'Pfingstmontag', 'easter', 50);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-de-07', 'de', 7, 'Tag der Deutschen Einheit', 'fixed', 10, 3, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-de-08', 'de', 8, 'Erster Weihnachtstag', 'fixed', 12, 25, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-de-09', 'de', 9, 'Zweiter Weihnachtstag', 'fixed', 12, 26, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-fr-01', 'fr', 1, 'Jour de l''An', 'fixed', 1, 1, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, offset_days) VALUES ('seed-fr-02', 'fr', 2, 'Lundi de Pâques', 'easter', 1);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-fr-03', 'fr', 3, 'Fête du Travail', 'fixed', 5, 1, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-fr-04', 'fr', 4, 'Victoire 1945', 'fixed', 5, 8, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, offset_days) VALUES ('seed-fr-05', 'fr', 5, 'Ascension', 'easter', 39);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, offset_days) VALUES ('seed-fr-06', 'fr', 6, 'Lundi de Pentecôte', 'easter', 50);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-fr-07', 'fr', 7, 'Fête nationale', 'fixed', 7, 14, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-fr-08', 'fr', 8, 'Assomption', 'fixed', 8, 15, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-fr-09', 'fr', 9, 'Toussaint', 'fixed', 11, 1, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-fr-10', 'fr', 10, 'Armistice 1918', 'fixed', 11, 11, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-fr-11', 'fr', 11, 'Noël', 'fixed', 12, 25, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-es-01', 'es', 1, 'Año Nuevo', 'fixed', 1, 1, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-es-02', 'es', 2, 'Epifanía del Señor', 'fixed', 1, 6, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, offset_days) VALUES ('seed-es-03', 'es', 3, 'Viernes Santo', 'easter', -2);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-es-04', 'es', 4, 'Fiesta del Trabajo', 'fixed', 5, 1, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-es-05', 'es', 5, 'Asunción de la Virgen', 'fixed', 8, 15, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-es-06', 'es', 6, 'Fiesta Nacional de España', 'fixed', 10, 12, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-es-07', 'es', 7, 'Todos los Santos', 'fixed', 11, 1, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-es-08', 'es', 8, 'Día de la Constitución', 'fixed', 12, 6, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-es-09', 'es', 9, 'Inmaculada Concepción', 'fixed', 12, 8, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-es-10', 'es', 10, 'Navidad', 'fixed', 12, 25, 'none');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-gb-01', 'gb', 1, 'New Year''s Day', 'fixed', 1, 1, 'next_free');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, offset_days) VALUES ('seed-gb-02', 'gb', 2, 'Good Friday', 'easter', -2);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, offset_days) VALUES ('seed-gb-03', 'gb', 3, 'Easter Monday', 'easter', 1);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, weekday, nth) VALUES ('seed-gb-04', 'gb', 4, 'Early May bank holiday', 'nth_weekday', 5, 1, 1);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, weekday, nth) VALUES ('seed-gb-05', 'gb', 5, 'Spring bank holiday', 'nth_weekday', 5, 1, -1);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, weekday, nth) VALUES ('seed-gb-06', 'gb', 6, 'Summer bank holiday', 'nth_weekday', 8, 1, -1);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-gb-07', 'gb', 7, 'Christmas Day', 'fixed', 12, 25, 'next_free');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-gb-08', 'gb', 8, 'Boxing Day', 'fixed', 12, 26, 'next_free');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-us-01', 'us', 1, 'New Year''s Day', 'fixed', 1, 1, 'nearest');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, weekday, nth) VALUES ('seed-us-02', 'us', 2, 'Martin Luther King Jr. Day', 'nth_weekday', 1, 1, 3);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, weekday, nth) VALUES ('seed-us-03', 'us', 3, 'Presidents'' Day', 'nth_weekday', 2, 1, 3);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, weekday, nth) VALUES ('seed-us-04', 'us', 4, 'Memorial Day', 'nth_weekday', 5, 1, -1);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-us-05', 'us', 5, 'Juneteenth', 'fixed', 6, 19, 'nearest');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-us-06', 'us', 6, 'Independence Day', 'fixed', 7, 4, 'nearest');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, weekday, nth) VALUES ('seed-us-07', 'us', 7, 'Labor Day', 'nth_weekday', 9, 1, 1);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, weekday, nth) VALUES ('seed-us-08', 'us', 8, 'Columbus Day', 'nth_weekday', 10, 1, 2);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-us-09', 'us', 9, 'Veterans Day', 'fixed', 11, 11, 'nearest');
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, weekday, nth) VALUES ('seed-us-10', 'us', 10, 'Thanksgiving', 'nth_weekday', 11, 4, 4);
INSERT INTO holiday_rules (id, calendar_code, sort_order, label, kind, month, day, observance) VALUES ('seed-us-11', 'us', 11, 'Christmas Day', 'fixed', 12, 25, 'nearest');
