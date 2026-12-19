<?php

return [
    /*
     * Default backup destination. User data only; never application binaries.
     */
    'destination' => env('APPLYMATE_BACKUP_DESTINATION', storage_path('app/backups')),

    /*
     * Additional destinations: every finished backup is also copied to each
     * of these directories (comma-separated env list). Copies are plain
     * file copies of the final archive (encrypted when encryption is on);
     * the primary destination and BackupRecord remain canonical.
     */
    'destination_paths' => array_values(array_filter(array_map(
        'trim',
        explode(',', (string) env('APPLYMATE_BACKUP_DESTINATION_PATHS', ''))
    ))),

    /*
     * Scheduled backups are opt-in. The scheduler never starts a persistent
     * daemon; it is driven by the existing Laravel scheduler.
     */
    'schedule' => [
        'enabled' => (bool) env('APPLYMATE_BACKUP_SCHEDULE_ENABLED', false),
        'expression' => env('APPLYMATE_BACKUP_SCHEDULE_EXPRESSION', 'daily'),
    ],

    /*
     * Retention never deletes anything unless the owner explicitly enables it
     * and confirms each pruning operation.
     */
    'retention' => [
        'enabled' => (bool) env('APPLYMATE_BACKUP_RETENTION_ENABLED', false),
        'keep_days' => (int) env('APPLYMATE_BACKUP_RETENTION_DAYS', 30),
    ],

    'encryption' => [
        'enabled' => (bool) env('APPLYMATE_BACKUP_ENCRYPTION_ENABLED', false),
        // Fallback passphrase used when encryption is enabled but a caller
        // supplies no password. Prefer per-request passwords via the API;
        // never commit a real value here.
        'passphrase' => env('APPLYMATE_BACKUP_ENCRYPTION_PASSPHRASE'),
        'cipher' => 'aes-256-gcm',
        'kdf' => 'argon2id',
        'chunk_bytes' => (int) env('APPLYMATE_BACKUP_ENCRYPTION_CHUNK_BYTES', 1048576),
        'memory_kb' => 65536,
        'time_cost' => 3,
        'parallelism' => 1,
    ],

    'max_archive_bytes' => (int) env('APPLYMATE_BACKUP_MAX_ARCHIVE_BYTES', 2147483648),

    /*
     * Upper bound on the total uncompressed size a backup archive may expand
     * to during verification and restore (decompression-bomb guard).
     */
    'max_uncompressed_bytes' => (int) env('APPLYMATE_BACKUP_MAX_UNCOMPRESSED_BYTES', 4294967296),

    /*
     * Candidate directories for database client binaries. No global PATH
     * assumption is made; the first existing executable wins.
     */
    'binaries' => [
        'mariadb_dump_names' => ['mariadb-dump.exe', 'mysqldump.exe', 'mariadb-dump', 'mysqldump'],
        'mariadb_client_names' => ['mariadb.exe', 'mysql.exe', 'mariadb', 'mysql'],
        'install_root' => env('APPLYMATE_INSTALL_ROOT'),
        'extra_dump_dirs' => [],
    ],

    'audit_log' => storage_path('logs/backup-audit.log'),
];
