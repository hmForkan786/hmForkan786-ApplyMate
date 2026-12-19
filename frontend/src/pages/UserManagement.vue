<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import api from '@/services/api';
import { userService, type ManagedUser, type UserListResponse } from '@/services/users';
import { useAuthStore } from '@/stores/auth';

interface RoleOption {
    name: string;
    display_name: string;
    is_super_admin: boolean;
}

const auth = useAuthStore();
const users = ref<ManagedUser[]>([]);
const roles = ref<RoleOption[]>([]);
const loading = ref(false);
const saving = ref(false);
const error = ref('');
const message = ref('');
const search = ref('');
const roleFilter = ref('');
const statusFilter = ref('all');
const currentPage = ref(1);
const lastPage = ref(1);
const total = ref(0);

const createOpen = ref(false);
const editOpen = ref(false);
const detailsOpen = ref(false);
const selected = ref<ManagedUser | null>(null);

const createForm = ref({ name: '', email: '', password: '', password_confirmation: '', role: 'user' });
const editForm = ref({ name: '', email: '', role: '' });

const canCreate = computed(() => auth.hasPermission('users.create'));
const canUpdate = computed(() => auth.hasPermission('users.update'));
const canSuspend = computed(() => auth.hasPermission('users.suspend'));
const canRestore = computed(() => auth.hasPermission('users.restore'));
const canAssignRoles = computed(() => auth.hasPermission('roles.assign') && auth.isSuperAdmin);
const assignableRoles = computed(() =>
    roles.value.filter((role) => canAssignRoles.value || (role.name !== 'admin' && !role.is_super_admin)),
);

function explain(err: unknown, fallback: string): string {
    const response = (err as { response?: { data?: { message?: string; errors?: Record<string, string[]> } } }).response;
    if (response?.data?.errors) {
        return Object.values(response.data.errors).flat().join(' ');
    }
    return response?.data?.message ?? (err instanceof Error ? err.message : fallback);
}

async function loadRoles(): Promise<void> {
    try {
        const { data } = await api.get<{ roles: RoleOption[] }>('/admin/rbac');
        roles.value = data.roles ?? [];
    } catch {
        error.value = 'Unable to load roles. Role filters may be limited.';
    }
}

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const { data } = await userService.list({
            search: search.value || undefined,
            role: roleFilter.value || undefined,
            status: statusFilter.value === 'all' ? undefined : statusFilter.value,
            per_page: 15,
            page: currentPage.value,
        });
        const payload = data as UserListResponse;
        users.value = payload.data ?? [];
        currentPage.value = payload.meta?.current_page ?? 1;
        lastPage.value = payload.meta?.last_page ?? 1;
        total.value = payload.meta?.total ?? 0;
    } catch (err) {
        error.value = explain(err, 'Unable to load users.');
    } finally {
        loading.value = false;
    }
}

function applyFilters(): void {
    currentPage.value = 1;
    void load();
}

function goTo(page: number): void {
    if (page < 1 || page > lastPage.value) return;
    currentPage.value = page;
    void load();
}

function openCreate(): void {
    createForm.value = { name: '', email: '', password: '', password_confirmation: '', role: 'user' };
    error.value = '';
    message.value = '';
    createOpen.value = true;
}

async function saveCreate(): Promise<void> {
    saving.value = true;
    error.value = '';
    message.value = '';
    try {
        await userService.create({ ...createForm.value });
        createOpen.value = false;
        message.value = 'User created.';
        await load();
    } catch (err) {
        error.value = explain(err, 'Unable to create user.');
    } finally {
        saving.value = false;
    }
}

function openEdit(user: ManagedUser): void {
    selected.value = user;
    editForm.value = { name: user.name, email: user.email, role: user.roles[0] ?? 'user' };
    error.value = '';
    message.value = '';
    editOpen.value = true;
}

async function saveEdit(): Promise<void> {
    if (!selected.value) return;
    saving.value = true;
    error.value = '';
    message.value = '';
    try {
        await userService.update(selected.value.id, { name: editForm.value.name, email: editForm.value.email });
        if (canAssignRoles.value && editForm.value.role && editForm.value.role !== selected.value.roles[0]) {
            await userService.assignRole(selected.value.id, editForm.value.role);
        }
        editOpen.value = false;
        message.value = 'User updated.';
        await load();
    } catch (err) {
        error.value = explain(err, 'Unable to update user.');
    } finally {
        saving.value = false;
    }
}

async function changeStatus(user: ManagedUser, suspend: boolean): Promise<void> {
    const action = suspend ? 'deactivate' : 'activate';
    if (!window.confirm(`${action[0].toUpperCase()}${action.slice(1)} ${user.email}?`)) return;
    error.value = '';
    message.value = '';
    try {
        if (suspend) await userService.suspend(user.id);
        else await userService.restore(user.id);
        message.value = `User ${action}d.`;
        await load();
    } catch (err) {
        error.value = explain(err, 'Unable to change account status.');
    }
}

function openDetails(user: ManagedUser): void {
    selected.value = user;
    detailsOpen.value = true;
}

onMounted(() => {
    void loadRoles();
    void load();
});
</script>

<template>
    <div>
        <PageHeading
            title="User Management"
            description="Create and manage ApplyMate accounts, roles and account status."
        />

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="message" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">{{ message }}</p>

        <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <form class="grid gap-3 sm:grid-cols-4" @submit.prevent="applyFilters">
                <label class="text-xs font-medium text-slate-600">
                    Search
                    <input v-model="search" type="search" placeholder="Name or email" class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                </label>
                <label class="text-xs font-medium text-slate-600">
                    Role
                    <select v-model="roleFilter" class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                        <option value="">All roles</option>
                        <option v-for="role in roles" :key="role.name" :value="role.name">{{ role.name }}</option>
                    </select>
                </label>
                <label class="text-xs font-medium text-slate-600">
                    Status
                    <select v-model="statusFilter" class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                        <option value="all">All</option>
                        <option value="active">Active</option>
                        <option value="suspended">Suspended</option>
                    </select>
                </label>
                <div class="flex items-end gap-2">
                    <button type="submit" class="rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white">Apply</button>
                    <button v-if="canCreate" type="button" class="rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900" @click="openCreate">New user</button>
                </div>
            </form>
        </section>

        <section class="rounded-xl border border-slate-200 bg-white shadow-sm">
            <p v-if="loading" class="p-8 text-center text-sm text-slate-500">Loading users…</p>
            <template v-else>
                <div v-if="users.length === 0" class="p-8 text-center text-sm text-slate-500">No users match the current filters.</div>
                <div v-else class="overflow-x-auto">
                    <table class="min-w-full divide-y divide-slate-200 text-sm">
                        <thead class="bg-slate-50 text-left text-xs uppercase tracking-wide text-slate-500">
                            <tr>
                                <th class="px-4 py-3">Name</th>
                                <th class="px-4 py-3">Email</th>
                                <th class="px-4 py-3">Role</th>
                                <th class="px-4 py-3">Status</th>
                                <th class="px-4 py-3">Registered</th>
                                <th class="px-4 py-3">Actions</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-slate-100">
                            <tr v-for="user in users" :key="user.id">
                                <td class="px-4 py-3 font-medium text-slate-900">{{ user.name }}</td>
                                <td class="px-4 py-3 text-slate-600">{{ user.email }}</td>
                                <td class="px-4 py-3">{{ user.roles.join(', ') || '—' }}</td>
                                <td class="px-4 py-3">
                                    <span class="rounded-full px-2 py-0.5 text-xs font-medium" :class="user.status === 'active' ? 'bg-emerald-100 text-emerald-800' : 'bg-amber-100 text-amber-800'">
                                        {{ user.status }}
                                    </span>
                                </td>
                                <td class="px-4 py-3 text-xs text-slate-500">{{ user.created_at ?? '—' }}</td>
                                <td class="px-4 py-3">
                                    <div class="flex flex-wrap gap-2">
                                        <button type="button" class="text-xs font-medium text-emerald-600 hover:text-emerald-500" @click="openDetails(user)">View</button>
                                        <button v-if="canUpdate && (!user.is_super_admin || auth.isSuperAdmin)" type="button" class="text-xs font-medium text-slate-600 hover:text-slate-900" @click="openEdit(user)">Edit</button>
                                        <button v-if="canSuspend && user.status === 'active'" type="button" class="text-xs font-medium text-amber-600 hover:text-amber-500" @click="changeStatus(user, true)">Deactivate</button>
                                        <button v-if="canRestore && user.status === 'suspended'" type="button" class="text-xs font-medium text-emerald-600 hover:text-emerald-500" @click="changeStatus(user, false)">Activate</button>
                                    </div>
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </template>
            <div class="flex items-center justify-between border-t border-slate-200 px-4 py-3 text-xs text-slate-500">
                <span>{{ total }} users · page {{ currentPage }} of {{ lastPage }}</span>
                <div class="flex gap-2">
                    <button type="button" class="rounded border border-slate-300 px-3 py-1" :disabled="currentPage <= 1" @click="goTo(currentPage - 1)">Previous</button>
                    <button type="button" class="rounded border border-slate-300 px-3 py-1" :disabled="currentPage >= lastPage" @click="goTo(currentPage + 1)">Next</button>
                </div>
            </div>
        </section>

        <div v-if="createOpen" class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4" @click.self="createOpen = false">
            <form class="w-full max-w-lg rounded-xl bg-white p-6 shadow-xl" @submit.prevent="saveCreate">
                <h2 class="text-lg font-semibold text-slate-900">Create user</h2>
                <div class="mt-4 grid gap-3">
                    <label class="text-xs font-medium text-slate-600">Name<input v-model="createForm.name" type="text" required class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" /></label>
                    <label class="text-xs font-medium text-slate-600">Email<input v-model="createForm.email" type="email" required class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" /></label>
                    <label class="text-xs font-medium text-slate-600">Password<input v-model="createForm.password" type="password" required minlength="12" class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" /></label>
                    <p class="-mt-2 text-[11px] text-slate-400">At least 12 characters with upper and lower case, a number and a symbol.</p>
                    <label class="text-xs font-medium text-slate-600">Confirm password<input v-model="createForm.password_confirmation" type="password" required class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" /></label>
                    <label v-if="assignableRoles.length" class="text-xs font-medium text-slate-600">Role
                        <select v-model="createForm.role" class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                            <option v-for="role in assignableRoles" :key="role.name" :value="role.name">{{ role.name }}</option>
                        </select>
                    </label>
                </div>
                <div class="mt-5 flex justify-end gap-2">
                    <button type="button" class="rounded-lg border border-slate-300 px-4 py-2 text-sm" @click="createOpen = false">Cancel</button>
                    <button type="submit" :disabled="saving" class="rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900 disabled:opacity-60">Create</button>
                </div>
            </form>
        </div>

        <div v-if="editOpen && selected" class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4" @click.self="editOpen = false">
            <form class="w-full max-w-lg rounded-xl bg-white p-6 shadow-xl" @submit.prevent="saveEdit">
                <h2 class="text-lg font-semibold text-slate-900">Edit user</h2>
                <p class="mt-1 text-xs text-slate-500">Role: {{ selected.roles.join(', ') || '—' }} · Status: {{ selected.status }}</p>
                <div class="mt-4 grid gap-3">
                    <label class="text-xs font-medium text-slate-600">Name<input v-model="editForm.name" type="text" required class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" /></label>
                    <label class="text-xs font-medium text-slate-600">Email<input v-model="editForm.email" type="email" required class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" /></label>
                    <label v-if="canAssignRoles && assignableRoles.length" class="text-xs font-medium text-slate-600">Role
                        <select v-model="editForm.role" class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                            <option v-for="role in assignableRoles" :key="role.name" :value="role.name">{{ role.name }}</option>
                        </select>
                    </label>
                </div>
                <div class="mt-5 flex justify-end gap-2">
                    <button type="button" class="rounded-lg border border-slate-300 px-4 py-2 text-sm" @click="editOpen = false">Cancel</button>
                    <button type="submit" :disabled="saving" class="rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900 disabled:opacity-60">Save</button>
                </div>
            </form>
        </div>

        <div v-if="detailsOpen && selected" class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4" @click.self="detailsOpen = false">
            <div class="w-full max-w-lg rounded-xl bg-white p-6 shadow-xl">
                <h2 class="text-lg font-semibold text-slate-900">User details</h2>
                <dl class="mt-4 grid grid-cols-2 gap-3 text-sm">
                    <dt class="text-slate-500">Name</dt><dd class="text-slate-900">{{ selected.name }}</dd>
                    <dt class="text-slate-500">Email</dt><dd class="text-slate-900">{{ selected.email }}</dd>
                    <dt class="text-slate-500">Roles</dt><dd class="text-slate-900">{{ selected.roles.join(', ') || '—' }}</dd>
                    <dt class="text-slate-500">Status</dt><dd class="text-slate-900">{{ selected.status }}</dd>
                    <dt class="text-slate-500">Registered</dt><dd class="text-slate-900">{{ selected.created_at ?? '—' }}</dd>
                    <dt class="text-slate-500">Updated</dt><dd class="text-slate-900">{{ selected.updated_at ?? '—' }}</dd>
                </dl>
                <div class="mt-5 flex justify-end">
                    <button type="button" class="rounded-lg border border-slate-300 px-4 py-2 text-sm" @click="detailsOpen = false">Close</button>
                </div>
            </div>
        </div>
    </div>
</template>
