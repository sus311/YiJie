<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NButton, NForm, NFormItem, NInput, NModal, NSelect } from 'naive-ui'
import { emptyEntry, type WordEntry } from '../lib/types'

const props = defineProps<{
  show: boolean
  entry: WordEntry | null
  saving?: boolean
}>()
const emit = defineEmits<{
  (e: 'update:show', v: boolean): void
  (e: 'save', entry: WordEntry): void
}>()

const posOptions = ['n.', 'v.', 'adj.', 'adv.', 'prep.', 'conj.', 'pron.', 'art.', 'num.', 'int.', 'phrase'].map((v) => ({
  label: v,
  value: v,
}))

const draft = ref<WordEntry>(emptyEntry())

watch(
  () => props.show,
  (s) => {
    if (s) {
      const e = props.entry ? JSON.parse(JSON.stringify(props.entry)) : emptyEntry()
      if (e.examples.length === 0) e.examples = [{ english: '', chinese: '' }]
      draft.value = e
    }
  },
)

const valid = computed(() => draft.value.word.trim() && draft.value.meaning.trim())

function save() {
  const e = JSON.parse(JSON.stringify(draft.value)) as WordEntry
  e.examples = e.examples.filter((x) => x.english.trim() || x.chinese.trim())
  emit('save', e)
}
</script>

<template>
  <NModal
    :show="show"
    preset="card"
    :title="entry?.id ? '编辑词条' : '新增词条'"
    style="width: 520px"
    :mask-closable="false"
    @update:show="(v: boolean) => emit('update:show', v)"
  >
    <NForm label-placement="top" size="small">
      <div class="grid2">
        <NFormItem label="单词" required>
          <NInput v-model:value="draft.word" placeholder="例如 retrieve" />
        </NFormItem>
        <NFormItem label="音标">
          <NInput v-model:value="draft.phonetic" placeholder="/rɪˈtriːv/" />
        </NFormItem>
      </div>
      <NFormItem label="中文释义" required>
        <NInput v-model:value="draft.meaning" placeholder="检索；取回" />
      </NFormItem>
      <NFormItem label="词性">
        <NSelect v-model:value="draft.part_of_speech" :options="posOptions" clearable placeholder="可选" />
      </NFormItem>
      <NFormItem v-for="(ex, i) in draft.examples" :key="i" :label="`例句 ${i + 1}`">
        <div class="examples">
          <NInput v-model:value="ex.english" placeholder="英文例句" />
          <NInput v-model:value="ex.chinese" placeholder="中文翻译" />
        </div>
      </NFormItem>
    </NForm>
    <template #footer>
      <div class="footer">
        <span class="muted small">保存后会标记为「已手动编辑」，再次查询时会保留手动编辑</span>
        <div class="spacer" />
        <NButton size="small" @click="emit('update:show', false)">取消</NButton>
        <NButton size="small" type="primary" :disabled="!valid" :loading="saving" @click="save">保存</NButton>
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.grid2 {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}
.examples {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
  width: 100%;
}
.footer {
  display: flex;
  align-items: center;
  gap: 8px;
}
.small {
  font-size: 12px;
}
</style>
