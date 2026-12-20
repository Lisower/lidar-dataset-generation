<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { Check, Search } from "lucide-vue-next";
import type { PresetDto } from "../api";

const props = defineProps<{ presets: PresetDto[]; selected: string; disabled: boolean }>();
const emit = defineEmits<{ (e: "select", id: string): void }>();
const query = ref("");
const list = ref<HTMLElement>();
const normalize = (text: string) => text.toLowerCase().replaceAll("ё", "е").trim();
const groups = computed(() => {
  const match = normalize(query.value);
  const items = new Map<string, PresetDto[]>();
  for (const item of props.presets) {
    const group = item.group || "Другие";
    if (!normalize(`${item.name} ${item.id} ${group}`).includes(match)) continue;
    if (!items.has(group)) items.set(group, []);
    items.get(group)!.push(item);
  }
  return Array.from(items, ([name, presets]) => ({
    name, presets: presets.sort((a, b) => a.name.localeCompare(b.name, "ru")),
  }));
});
const selection = computed(() => props.presets.find((p) => p.id === props.selected));
onMounted(() => {
  const active = list.value?.querySelector<HTMLElement>('[aria-pressed="true"]');
  if (active && list.value) list.value.scrollTop = Math.max(0, active.offsetTop - 34);
});
</script>

<template>
  <div class="picker">
    <label class="search">
      <Search :size="15" aria-hidden="true" />
      <input id="field-terrain" v-model="query" type="search" :disabled="disabled"
        placeholder="Поиск по названию или ID" aria-label="Поиск территории" />
    </label>
    <div ref="list" class="results" role="group" aria-label="Пресеты территорий">
      <p v-if="!groups.length" class="muted" role="status">Ничего не найдено</p>
      <section v-for="group in groups" :key="group.name">
        <h3>{{ group.name }} · {{ group.presets.length }}</h3>
        <button v-for="item in group.presets" :key="item.id" type="button"
          :disabled="disabled" :data-terrain="item.id" :aria-pressed="item.id === selected"
          :title="item.id" @click="emit('select', item.id)">
          {{ item.name }}
          <Check v-if="item.id === selected" :size="16" aria-hidden="true" />
        </button>
      </section>
    </div>
    <p v-if="selection" class="muted">{{ selection.name }} · {{ selected }}</p>
    <p v-else class="missing" role="alert">Пресет «{{ selected }}» отсутствует. Выберите другую территорию.</p>
  </div>
</template>

<style scoped>
.picker { display: grid; gap: var(--space-2); min-width: 0; }
.search { position: relative; }
.search svg { position: absolute; top: 10px; left: 10px; color: var(--muted); }
input { padding-left: 32px; }
.results {
  position: relative;
  height: clamp(165px, 26vh, 310px);
  overflow-y: auto;
  overscroll-behavior: contain;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--bg);
}
h3, .results p {
  padding: 6px 10px;
  color: var(--muted);
  font-size: 12px;
}
h3 { position: sticky; top: 0; background: var(--surface-2); }
button {
  background: transparent;
  border: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  text-align: left;
  cursor: pointer;
  width: 100%;
  padding: 6px 10px;
  scroll-margin-top: 32px;
}
button:hover { background: var(--surface-2); }
button:focus-visible { outline-offset: -2px; }
button[aria-pressed="true"] {
  box-shadow: inset 3px 0 var(--accent);
  background: color-mix(in srgb, var(--accent) 23%, var(--bg));
  font-weight: 600;
}
p { font-size: 12px; overflow-wrap: anywhere; }
.missing { color: var(--danger); }
</style>
