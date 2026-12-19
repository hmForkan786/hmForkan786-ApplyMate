<script setup lang="ts">
import { onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import api from '@/services/api';
import { useAuthStore } from '@/stores/auth';

interface RoleView {
    id: number;
    name: string;
    display_name: string;
    is_super_admin: boolean;
    permissions: string[];
}

const auth = useAuthStore();
const loading = ref(true);
const saving = ref(false);
const error = ref('');
const message = ref('');
const roles = ref<RoleView[]>([]);
const permissions = ref<string[]>([]);
const selectedRoleId = ref<number | null>(null);
const selectedPermissions = ref<string[]>([]);
const targetUserId = ref('');
const targetRole = ref('');

const selectedRole = (): RoleView | null =>
    roles.value.find((role) => role.id === selectedRoleId.value) ?? null;

const canManage = (): boolean => auth.isSuperAdmin;

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const { data } = await api.get('/admin/rbac');
        roles.value = data.roles ?? [];
        permissions.value = data.permissions ?? [];
        if (selectedRoleId.value === null && roles.value.length > 0) {
            selectRole(roles.value[0]);
        }
    } catch {
        error.value = 'Unable to load roles and permissions. Admin authorization is required.';
    } finally {
        loading.value = false;
    }
}

function selectRole(role: RoleView): void {
    selectedRoleId.value = role.id;
    selectedPermissions.value = [...role.permissions];
    targetRole.value = role.is_super_admin ? '' : role.name;
}

function toggle(permission: string, event: Event): void {
    const checked = (event.target as HTMLInputElement).checked;
    if (checked && !selectedPermissions.value.includes(permission)) {
        selectedPermissions.value.push(permission);
    }
    if (!checked) {
        selectedPermissions.value = selectedPermissions.value.filter((item) => item !== permission);
    }
}

async function savePermissions(): Promise<void> {
    const role = selectedRole();
    if (!role || role.is_super_admin || !canManage()) return;
    if (!window.confirm(`Replace permissions for role "${role.name}" with the selected list?`)) return;

    saving.value = true;
    error.value = '';
    message.value = '';
    try {
        const { data } = await api.put(`/admin/rbac/roles/${role.id}/permissions`, {
            permissions: selectedPermissions.value,
        });
        message.value = data.message ?? 'Permissions updated.';
        await load();
    } catch {
        error.value = 'Permission update was rejected by the backend.';
    } finally {
        saving.value = false;
    }
}

async function assignRole(): Promise<void> {
    const userId = Number(targetUserId.value);
    if (!Number.isInteger(userId) || userId <= 0 || !targetRole.value || !canManage()) return;
    if (!window.confirm(`Assign role "${targetRole.value}" to user #${userId}?`)) return;

    saving.value = true;
    error.value = '';
    message.value = '';
    try {
        const { data } = await api.post(`/admin/rbac/users/${userId}/roles`, { role: targetRole.value });
        message.value = data.message ?? 'Role assigned.';
    } catch {
        error.value = 'Role assignment was rejected by the backend.';
    } finally {
        saving.value = false;
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading
            title="Roles & Permissions"
            description="Inspect role grants and manage explicit permissions. Super Admin authority is protected."
        />

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="message" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">{{ message }}</p>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading…</p>
        </div>

        <template v-else>
            <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Roles</h2>
                <div class="mt-3 flex flex-wrap gap-2">
                    <button
                        v-for="role in roles"
                        :key="role.id"
                        type="button"
                        class="rounded-lg border px-3 py-2 text-sm"
                        :class="role.id === selectedRoleId ? 'border-emerald-500 bg-emerald-50 text-emerald-800' : 'border-slate-300 text-slate-700'"
                        @click="selectRole(role)"
                    >
                        {{ role.name }}
                        <span v-if="role.is_super_admin" class="ml-1 text-xs text-slate-500">(protected)</span>
                    </button>
                </div>
                <p v-if="selectedRole()" class="mt-3 text-xs text-slate-500">
                    {{ selectedRole()?.display_name }} · {{ selectedRole()?.permissions.length }} granted permissions
                </p>
            </section>

            <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Permission grants</h2>
                <p v-if="selectedRole()?.is_super_admin" class="mt-2 text-sm text-slate-500">
                    Super Admin permissions are implicit and read-only.
                </p>
                <p v-else-if="!canManage()" class="mt-2 text-sm text-slate-500">
                    Your role can view permissions but cannot change them.
                </p>
                <div class="mt-3 grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                    <label
                        v-for="permission in permissions"
                        :key="permission"
                        class="flex items-center gap-2 text-xs text-slate-700"
                    >
                        <input
                            type="checkbox"
                            class="h-4 w-4"
                            :checked="selectedPermissions.includes(permission)"
                            :disabled="selectedRole()?.is_super_admin || !canManage()"
                            @change="toggle(permission, $event)"
                        />
                        <span>{{ permission }}</span>
                    </label>
                </div>
                <button
                    v-if="selectedRole() && !selectedRole()?.is_super_admin && canManage()"
                    type="button"
                    class="mt-4 rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900 disabled:opacity-60"
                    :disabled="saving"
                    @click="savePermissions"
                >
                    {{ saving ? 'Saving…' : 'Save permission grants' }}
                </button>
            </section>

            <section v-if="canManage()" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Assign a role</h2>
                <p class="mt-1 text-xs text-slate-500">Super Admin role cannot be assigned here.</p>
                <div class="mt-3 flex flex-wrap items-end gap-3">
                    <label class="text-xs font-medium text-slate-600">
                        User ID
                        <input v-model="targetUserId" type="number" min="1" class="mt-1 block w-40 rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                    </label>
                    <label class="text-xs font-medium text-slate-600">
                        Role
                        <select v-model="targetRole" class="mt-1 block w-48 rounded-lg border border-slate-300 px-3 py-2 text-sm">
                            <option value="" disabled>Select role</option>
                            <option v-for="role in roles.filter((r) => !r.is_super_admin)" :key="role.id" :value="role.name">
                                {{ role.name }}
                            </option>
                        </select>
                    </label>
                    <button
                        type="button"
                        class="rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white disabled:opacity-60"
                        :disabled="saving || !targetUserId || !targetRole"
                        @click="assignRole"
                    >
                        Assign role
                    </button>
                </div>
            </section>
        </template>
    </div>
</template>
