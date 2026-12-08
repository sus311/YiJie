import type { Worker as OcrWorker } from 'tesseract.js'
import workerAsset from 'tesseract.js/dist/worker.min.js?url'
import coreAsset from 'tesseract.js-core/tesseract-core-lstm.wasm.js?url'

export type OcrLanguage = 'eng' | 'chi_sim'

// 中文模型按字输出，字与字之间带空格；去掉两侧都是中文字符或全角标点的空格。
const CJK = '\\u3000-\\u30ff\\u3400-\\u9fff\\uf900-\\ufaff\\uff00-\\uffef'
const CJK_GAP = new RegExp(`(?<=[${CJK}]) +(?=[${CJK}])`, 'g')

function joinCjk(text: string) {
  return text.replace(CJK_GAP, '')
}

const SENTENCE_END = /[.!?:;。！？：；…]["'”’)）]?$/
const CJK_CHAR = new RegExp(`[${CJK}]`)
const CJK_END = new RegExp(`[${CJK}]$`)
const CJK_START = new RegExp(`^[${CJK}]`)
// 一行长度达到最长行的这个比例，才认为它是排版折行而不是独立的短行（菜单项、列表项）。
const WRAPPED_LINE_RATIO = 0.7
// 太短的行（菜单项、按钮、标题）不会是排版折行。宽度按英文字符计，一个汉字算 2。
const WRAPPED_LINE_MIN_WIDTH = 24

function visualWidth(line: string) {
  return [...line].reduce((sum, char) => sum + (CJK_CHAR.test(char) ? 2 : 1), 0)
}

// 把屏幕上自动折行的文字合并回段落，避免被当成一行一句分别翻译。
export function mergeWrappedLines(text: string) {
  const lines = text.split(/\n+/).map((line) => line.trim()).filter(Boolean)
  const longest = Math.max(0, ...lines.map(visualWidth))
  const paragraphs: string[] = []
  let previousIsWrapped = false
  for (const line of lines) {
    const last = paragraphs.length - 1
    if (last >= 0 && previousIsWrapped) {
      const previous = paragraphs[last]
      const noSpace = CJK_END.test(previous) && CJK_START.test(line)
      paragraphs[last] = previous + (noSpace ? '' : ' ') + line
    } else {
      paragraphs.push(line)
    }
    const width = visualWidth(line)
    previousIsWrapped = !SENTENCE_END.test(line) && width >= WRAPPED_LINE_MIN_WIDTH && width >= longest * WRAPPED_LINE_RATIO
  }
  return paragraphs.join('\n')
}

async function prepareImage(src: string) {
  const image = new Image()
  image.src = src
  await image.decode()

  // Give tightly cropped UI text a border and enlarge small glyphs.
  const { naturalWidth: width, naturalHeight: height } = image
  const scale = Math.min(height < 80 ? 2 : 1, 2400 / Math.max(width, height))
  const padding = 10
  const canvas = document.createElement('canvas')
  canvas.width = Math.max(1, Math.round(width * scale)) + padding * 2
  canvas.height = Math.max(1, Math.round(height * scale)) + padding * 2
  const context = canvas.getContext('2d')
  if (!context) throw new Error('无法处理截图')
  context.fillStyle = '#fff'
  context.fillRect(0, 0, canvas.width, canvas.height)
  context.drawImage(image, padding, padding, canvas.width - padding * 2, canvas.height - padding * 2)
  return { canvas, isLine: height < 75 && width > 1.75 * height }
}

export async function recognizeScreenshot(src: string, language: OcrLanguage): Promise<string> {
  const { canvas, isLine } = await prepareImage(src)
  const { createWorker, OEM, PSM } = await import('tesseract.js')
  let worker: OcrWorker | undefined
  let finished = false
  let timer: ReturnType<typeof setTimeout> | undefined

  try {
    const stopped = new Promise<never>((_, reject) => {
      timer = setTimeout(() => reject(new Error('截图识别超时，请重试')), 20000)
    })
    const ready = new Promise<OcrWorker>((resolve, reject) => {
      void createWorker(language, OEM.LSTM_ONLY, {
        workerPath: new URL(workerAsset, document.baseURI).href,
        corePath: new URL(coreAsset, document.baseURI).href,
        langPath: new URL('./ocr', document.baseURI).href,
        workerBlobURL: false,
        cacheMethod: 'none',
        gzip: false,
        errorHandler: (error) => reject(error),
      }).then(async (created) => {
        if (finished) await created.terminate()
        else {
          worker = created
          resolve(created)
        }
      }, reject)
    })
    const recognize = async (active: OcrWorker) => {
      await active.setParameters({ tessedit_pageseg_mode: isLine ? PSM.SINGLE_LINE : PSM.SPARSE_TEXT })
      const first = mergeWrappedLines(joinCjk((await active.recognize(canvas)).data.text.trim()))
      if (first) return first
      await active.setParameters({ tessedit_pageseg_mode: PSM.SINGLE_BLOCK })
      return mergeWrappedLines(joinCjk((await active.recognize(canvas)).data.text.trim()))
    }
    return await Promise.race([ready.then(recognize), stopped])
  } finally {
    finished = true
    clearTimeout(timer)
    await worker?.terminate()
  }
}
