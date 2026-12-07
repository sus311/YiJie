import { createDiscreteApi } from 'naive-ui'

// 全局消息与对话框（供非组件代码调用）
export const discrete = createDiscreteApi(['message', 'dialog', 'notification'])
export const message = discrete.message
export const dialog = discrete.dialog
