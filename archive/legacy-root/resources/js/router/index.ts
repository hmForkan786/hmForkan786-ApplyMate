import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router';
import { useAuthStore } from '@/stores/auth';

const routes: RouteRecordRaw[] = [
    {
        path: '/',
        name: 'dashboard',
        component: () => import('@/pages/Dashboard.vue'),
        meta: { title: 'Dashboard', requiresAuth: true },
    },
    {
        path: '/jobs',
        name: 'jobs',
        component: () => import('@/pages/Jobs.vue'),
        meta: { title: 'Discover Jobs', requiresAuth: true },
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
        // Client-side catch-all: send unknown paths back to the dashboard.
        path: '/:pathMatch(.*)*',
        redirect: { name: 'dashboard' },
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
        await auth.init();
    }

    if (to.meta.requiresAuth && !auth.isAuthenticated) {
        return {
            name: 'login',
            query: { redirect: to.fullPath },
        };
    }

    if (to.meta.requiresGuest && auth.isAuthenticated) {
        return { name: 'dashboard' };
    }

    return true;
});

export default router;
