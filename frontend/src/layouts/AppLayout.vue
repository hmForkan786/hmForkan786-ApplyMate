<script setup lang="ts">
import { ref } from 'vue';
import SidebarNav from '@/components/navigation/SidebarNav.vue';
import StatusBar from '@/components/navigation/StatusBar.vue';

const isMobileNavOpen = ref(false);

function closeMobileNav(): void {
    isMobileNavOpen.value = false;
}
</script>

<template>
    <div class="min-h-screen bg-slate-50 text-slate-800">
        <!-- Mobile top bar -->
        <header
            class="sticky top-0 z-30 flex items-center justify-between border-b border-slate-800 bg-slate-900 px-4 py-3 text-white lg:hidden"
        >
            <span class="text-sm font-semibold tracking-wide">ApplyMate</span>
            <button
                type="button"
                class="rounded-md p-2 text-slate-300 hover:bg-slate-800 hover:text-white focus:outline-none focus-visible:ring-2 focus-visible:ring-white"
                aria-label="Open navigation menu"
                :aria-expanded="isMobileNavOpen"
                @click="isMobileNavOpen = true"
            >
                <svg
                    class="h-5 w-5"
                    fill="none"
                    viewBox="0 0 24 24"
                    stroke-width="1.5"
                    stroke="currentColor"
                    aria-hidden="true"
                >
                    <path
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        d="M3.75 6.75h16.5M3.75 12h16.5m-16.5 5.25h16.5"
                    />
                </svg>
            </button>
        </header>

        <!-- Mobile overlay -->
        <div
            v-if="isMobileNavOpen"
            class="fixed inset-0 z-40 bg-slate-900/60 lg:hidden"
            aria-hidden="true"
            @click="closeMobileNav"
        ></div>

        <!-- Sidebar -->
        <aside
            class="fixed inset-y-0 left-0 z-50 w-64 transform bg-slate-900 transition-transform duration-200 lg:translate-x-0"
            :class="isMobileNavOpen ? 'translate-x-0' : '-translate-x-full'"
        >
            <SidebarNav @navigate="closeMobileNav" />
        </aside>

        <!-- Content area -->
        <div class="lg:pl-64">
            <main class="mx-auto max-w-7xl px-4 pt-8 pb-14 sm:px-6 lg:px-8">
                <router-view />
            </main>
        </div>

        <StatusBar />
    </div>
</template>
