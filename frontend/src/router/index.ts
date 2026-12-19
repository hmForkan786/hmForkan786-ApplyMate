import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router';
import { useAuthStore } from '@/stores/auth';
import { waitForBackend } from '@/services/api';

const routes: RouteRecordRaw[] = [
    {
        path: '/',
        name: 'dashboard',
        component: () => import('@/pages/Dashboard.vue'),
        meta: { title: 'Dashboard', requiresAuth: true },
    },
    {
        path: '/admin',
        name: 'admin-dashboard',
        component: () => import('@/pages/AdminDashboard.vue'),
        meta: {
            title: 'Admin Dashboard',
            requiresAuth: true,
            requiresAdmin: true,
            requiresPermission: 'dashboard.admin.view',
        },
    },
    {
        path: '/admin/users',
        name: 'admin-users',
        component: () => import('@/pages/UserManagement.vue'),
        meta: {
            title: 'User Management',
            requiresAuth: true,
            requiresAdmin: true,
            requiresPermission: 'users.view',
        },
    },
    {
        path: '/admin/roles',
        name: 'admin-roles',
        component: () => import('@/pages/AdminRoles.vue'),
        meta: {
            title: 'Roles & Permissions',
            requiresAuth: true,
            requiresAdmin: true,
            requiresPermission: 'roles.view',
        },
    },
    {
        path: '/jobs',
        name: 'jobs',
        component: () => import('@/pages/Jobs.vue'),
        meta: { title: 'Discover Jobs', requiresAuth: true },
    },
    {
        path: '/jobs/:id',
        name: 'job-details',
        component: () => import('@/pages/JobDetails.vue'),
        meta: { title: 'Job Details', requiresAuth: true },
    },
    {
        path: '/saved-searches',
        name: 'saved-searches',
        component: () => import('@/pages/SavedSearches.vue'),
        meta: { title: 'Saved Searches', requiresAuth: true },
    },
    {
        path: '/saved-jobs',
        name: 'saved-jobs',
        component: () => import('@/pages/SavedJobs.vue'),
        meta: { title: 'Saved Jobs', requiresAuth: true },
    },
    {
        path: '/analytics',
        name: 'analytics',
        component: () => import('@/pages/Analytics.vue'),
        meta: { title: 'Analytics', requiresAuth: true },
    },
    {
        path: '/recommended',
        name: 'recommended',
        component: () => import('@/pages/Recommended.vue'),
        meta: { title: 'Recommended Jobs', requiresAuth: true },
    },
    {
        path: '/applications',
        name: 'applications',
        component: () => import('@/pages/Applications.vue'),
        meta: { title: 'Applications', requiresAuth: true },
    },
    {
        path: '/notifications',
        name: 'notifications',
        component: () => import('@/pages/Notifications.vue'),
        meta: { title: 'Notifications', requiresAuth: true },
    },
    {
        path: '/profile',
        name: 'profile',
        component: () => import('@/pages/Profile.vue'),
        meta: { title: 'My Profile', requiresAuth: true },
    },
    {
        path: '/settings',
        name: 'settings',
        component: () => import('@/pages/Settings.vue'),
        meta: { title: 'Settings', requiresAuth: true },
    },
    {
        path: '/runtime',
        name: 'runtime-status',
        component: () => import('@/pages/RuntimeStatus.vue'),
        meta: { title: 'Runtime status', requiresAuth: true },
    },
    {
        path: '/backup',
        name: 'backup-restore',
        component: () => import('@/pages/BackupRestore.vue'),
        meta: { title: 'Backup & Restore', requiresAuth: true, requiresAdmin: true, requiresPermission: 'backups.view' },
    },
    {
        path: '/updates',
        name: 'updates',
        component: () => import('@/pages/Updates.vue'),
        meta: { title: 'Updates', requiresAuth: true, requiresAdmin: true, requiresPermission: 'system.updates.manage' },
    },
    {
        path: '/preferences',
        name: 'preferences',
        component: () => import('@/pages/Preferences.vue'),
        meta: { title: 'Job Preferences', requiresAuth: true },
    },
    {
        path: '/browser-automation',
        name: 'browser-automation',
        component: () => import('@/pages/BrowserAutomation.vue'),
        meta: { title: 'Browser Automation', requiresAuth: true },
    },
    {
        path: '/email',
        name: 'email-monitoring',
        component: () => import('@/pages/EmailMonitoring.vue'),
        meta: { title: 'Employer Emails', requiresAuth: true },
    },
    {
        path: '/job-source-library',
        name: 'source-dashboard',
        component: () => import('@/pages/sources/SourceDashboard.vue'),
        meta: { title: 'Source Dashboard', requiresAuth: true },
    },
    {
        path: '/job-source-library/import',
        name: 'source-import',
        component: () => import('@/pages/sources/SourceImport.vue'),
        meta: { title: 'Import Sources', requiresAuth: true },
    },
    {
        path: '/job-source-library/discover',
        name: 'source-discover',
        component: () => import('@/pages/sources/SourceDiscover.vue'),
        meta: { title: 'Discover Sources', requiresAuth: true },
    },
    {
        path: '/job-source-library/add',
        name: 'source-add',
        component: () => import('@/pages/sources/SourceAdd.vue'),
        meta: { title: 'Add Source Website', requiresAuth: true },
    },
    {
        path: '/job-source-library/library',
        name: 'source-library',
        component: () => import('@/pages/sources/SourceLibrary.vue'),
        meta: { title: 'Source Library', requiresAuth: true },
    },
    // These four pages pick their source from a selector, so they also need
    // top-level routes; without them the links fell through to /:id and
    // requested /job-source-library/NaN.
    {
        path: '/job-source-library/test',
        name: 'source-test-global',
        component: () => import('@/pages/sources/SourceTest.vue'),
        meta: { title: 'Test Source Connection', requiresAuth: true },
    },
    {
        path: '/job-source-library/sync-history',
        name: 'source-sync-history-global',
        component: () => import('@/pages/sources/SourceSyncHistory.vue'),
        meta: { title: 'Source Sync History', requiresAuth: true },
    },
    {
        path: '/job-source-library/health',
        name: 'source-health-global',
        component: () => import('@/pages/sources/SourceHealth.vue'),
        meta: { title: 'Source Health', requiresAuth: true },
    },
    {
        path: '/job-source-library/adapters',
        name: 'source-adapters-global',
        component: () => import('@/pages/sources/SourceAdapters.vue'),
        meta: { title: 'Source Adapters', requiresAuth: true },
    },
    {
        path: '/job-source-library/:id',
        name: 'source-details',
        component: () => import('@/pages/sources/SourceDetails.vue'),
        meta: { title: 'Source Details', requiresAuth: true },
    },
    {
        path: '/job-source-library/:id/integration',
        name: 'source-integration',
        component: () => import('@/pages/sources/SourceIntegration.vue'),
        meta: { title: 'Source Integration', requiresAuth: true },
    },
    {
        path: '/job-source-library/:id/test',
        name: 'source-test',
        component: () => import('@/pages/sources/SourceTest.vue'),
        meta: { title: 'Test Source Connection', requiresAuth: true },
    },
    {
        path: '/job-source-library/:id/sync-history',
        name: 'source-sync-history',
        component: () => import('@/pages/sources/SourceSyncHistory.vue'),
        meta: { title: 'Source Sync History', requiresAuth: true },
    },
    {
        path: '/job-source-library/:id/health',
        name: 'source-health',
        component: () => import('@/pages/sources/SourceHealth.vue'),
        meta: { title: 'Source Health', requiresAuth: true },
    },
    {
        path: '/job-source-library/:id/adapters',
        name: 'source-adapters',
        component: () => import('@/pages/sources/SourceAdapters.vue'),
        meta: { title: 'Source Adapters', requiresAuth: true },
    },
    {
        path: '/job-sources',
        name: 'job-sources',
        component: () => import('@/pages/JobSources.vue'),
        meta: { title: 'Job Sources', requiresAuth: true, requiresAdmin: true, requiresPermission: 'job-sources.view' },
    },
    {
        path: '/ai-settings',
        name: 'ai-settings',
        component: () => import('@/pages/AiSettings.vue'),
        meta: { title: 'AI Settings', requiresAuth: true, requiresAdmin: true, requiresPermission: 'ai.settings.view' },
    },
    {
        path: '/admin/audit-logs',
        name: 'admin-audit-logs',
        component: () => import('@/pages/AuditLogs.vue'),
        meta: { title: 'Audit Logs', requiresAuth: true, requiresAdmin: true },
    },
    {
        path: '/admin/system-settings',
        name: 'admin-system-settings',
        component: () => import('@/pages/SystemSettings.vue'),
        meta: { title: 'System Settings', requiresAuth: true, requiresAdmin: true },
    },
    {
        // Login/register render standalone (no app sidebar) via AuthLayout.
        path: '/',
        component: () => import('@/layouts/AuthLayout.vue'),
        meta: { layout: 'auth', requiresGuest: true },
        children: [
            {
                path: 'login',
                name: 'login',
                component: () => import('@/pages/auth/Login.vue'),
                meta: { title: 'Login' },
            },
            {
                path: 'register',
                name: 'register',
                component: () => import('@/pages/auth/Register.vue'),
                meta: { title: 'Register' },
            },
        ],
    },
    {
        path: '/forbidden',
        name: 'forbidden',
        component: () => import('@/pages/Forbidden.vue'),
        meta: { title: 'Access Denied' },
    },
    {
        // Unknown paths must be visible as missing, not silently rewritten to
        // the dashboard where a broken route definition would look like a
        // successful navigation.
        path: '/:pathMatch(.*)*',
        name: 'not-found',
        component: () => import('@/pages/NotFound.vue'),
        meta: { title: 'Page Not Found', requiresAuth: true },
    },
];

const router = createRouter({
    history: createWebHistory(),
    routes,
});

router.afterEach((to) => {
    const title = to.meta.title as string | undefined;
    document.title = title ? `${title} - ApplyMate` : 'ApplyMate';
});

/**
 * Route protection.
 *
 * The first navigation restores the session by asking the backend who
 * is authenticated (`/api/v1/auth/me`), so a page refresh keeps the
 * user logged in. Unauthenticated users are sent to the login page
 * (with the intended destination), while authenticated users are kept
 * away from the login/register pages.
 */
router.beforeEach(async (to) => {
    const auth = useAuthStore();

    if (!auth.initialized) {
        try {
            // Do not resolve session state before the managed backend listens.
            await waitForBackend();
            await auth.init();
        } catch {
            if (to.name !== 'login') {
                return { name: 'login' };
            }
            return true;
        }
    }

    if (to.meta.requiresAuth && !auth.isAuthenticated) {
        return {
            name: 'login',
            query: { redirect: to.fullPath },
        };
    }

    const requiredPermission = to.meta.requiresPermission as string | undefined;
    if (requiredPermission && !auth.hasPermission(requiredPermission)) {
        return { name: 'forbidden' };
    }

    if (to.meta.requiresAdmin && !auth.isAdmin) {
        return { name: 'forbidden' };
    }

    if (to.meta.requiresGuest && auth.isAuthenticated) {
        return { name: 'dashboard' };
    }

    return true;
});

export default router;
