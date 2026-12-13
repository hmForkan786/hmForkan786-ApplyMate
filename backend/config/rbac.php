<?php

return [
    /*
     * Canonical permission catalogue. Roles are granted explicit subsets of
     * these names; no permission is inferred from a role name alone.
     */
    'permissions' => [
        'dashboard.admin.view',
        'dashboard.user.view',
        'users.view',
        'users.create',
        'users.update',
        'users.delete',
        'users.suspend',
        'users.restore',
        'roles.view',
        'roles.create',
        'roles.update',
        'roles.delete',
        'roles.assign',
        'permissions.view',
        'permissions.assign',
        'ai.settings.view',
        'ai.settings.update',
        'ai.providers.manage',
        'ai.usage.view',
        'job-sources.view',
        'job-sources.create',
        'job-sources.update',
        'job-sources.delete',
        'backups.view',
        'backups.create',
        'backups.restore',
        'system.settings.view',
        'system.settings.update',
        'system.health.view',
        'system.updates.manage',
        'jobs.view',
        'jobs.save',
        'applications.view.own',
        'applications.manage.own',
        'resume.manage.own',
        'cover-letters.manage.own',
        'profile.manage.own',
    ],

    /*
     * Least-privilege initial grants. Super Admin is handled separately by
     * the is_super_admin flag, which implies every permission.
     */
    'role_permissions' => [
        'super-admin' => ['*'],
        'admin' => [
            'dashboard.admin.view',
            'users.view',
            'users.create',
            'users.update',
            'users.suspend',
            'users.restore',
            'ai.settings.view',
            'ai.settings.update',
            'ai.providers.manage',
            'ai.usage.view',
            'job-sources.view',
            'job-sources.create',
            'job-sources.update',
            'backups.view',
            'backups.create',
            'system.health.view',
            'system.updates.manage',
        ],
        'moderator' => [
            'dashboard.user.view',
            'users.view',
            'users.update',
            'jobs.view',
            'jobs.save',
            'applications.view.own',
            'resume.manage.own',
            'profile.manage.own',
        ],
        'user' => [
            'dashboard.user.view',
            'jobs.view',
            'jobs.save',
            'applications.view.own',
            'applications.manage.own',
            'resume.manage.own',
            'cover-letters.manage.own',
            'profile.manage.own',
        ],
    ],
];
