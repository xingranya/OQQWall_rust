import { useEffect, useRef, useState } from 'react'
import { Button, Chip, Input, Spinner, Switch, TextArea } from '@heroui/react'
import { Plus, RefreshCcw, RotateCcw, Sparkles, X } from 'lucide-react'
import {
  DEFAULT_NOISE_FILTER,
  DEFAULT_NOISE_KEYWORDS,
  DEFAULT_RENDER_STYLE,
  type NoiseFilterConfig,
  type RenderStyleConfig,
} from '../api/types'

type RenderPresetMeta = {
  id: string
  name: string
  desc: string
  bgStart: string
  bgEnd: string
  cardBg: string
  bubbleBg: string
  accent: string
  text: string
  meta: string
}

const RENDER_PRESETS: RenderPresetMeta[] = [
  {
    id: 'editorial_light',
    name: '素白刊物',
    desc: '石膏浅灰底与纯粹白卡，极简画册排版',
    bgStart: '#F3F3F1',
    bgEnd: '#ECECE9',
    cardBg: '#FFFFFF',
    bubbleBg: '#F7F7F5',
    accent: '#18181B',
    text: '#111113',
    meta: '#71717A',
  },
  {
    id: 'sunset_warm',
    name: '宣纸暖调',
    desc: '温润米白书页纸感与沉稳赤陶墨色',
    bgStart: '#F4EFE7',
    bgEnd: '#ECE5DA',
    cardBg: '#FCFBF8',
    bubbleBg: '#F5F1E9',
    accent: '#8B5A3C',
    text: '#1F1B17',
    meta: '#7B7166',
  },
  {
    id: 'mint_fresh',
    name: '青瓷素雅',
    desc: '克制灰绿石面与黛青墨色，清雅耐看',
    bgStart: '#EDF1EF',
    bgEnd: '#E6ECE9',
    cardBg: '#FFFFFF',
    bubbleBg: '#F5F7F6',
    accent: '#2D5D53',
    text: '#14201D',
    meta: '#647570',
  },
  {
    id: 'midnight_glass',
    name: '深墨画廊',
    desc: '哑光石墨黑与冷银灰层级，夜览质感',
    bgStart: '#0B0C0E',
    bgEnd: '#111317',
    cardBg: '#16181D',
    bubbleBg: '#1E2128',
    accent: '#D4D4D8',
    text: '#F4F4F5',
    meta: '#8E929B',
  },
  {
    id: 'classic',
    name: '经典气泡',
    desc: '原版紧凑灰底气泡风格',
    bgStart: '#F2F2F2',
    bgEnd: '#F2F2F2',
    cardBg: '#F2F2F2',
    bubbleBg: '#FFFFFF',
    accent: '#3F3F46',
    text: '#111111',
    meta: '#666666',
  },
]

type RenderStyleStudioProps = {
  style: RenderStyleConfig | undefined
  watermarkText: string
  onChange: (next: RenderStyleConfig) => void
  onWatermarkChange: (next: string) => void
}

export function RenderStyleStudio({
  style,
  watermarkText,
  onChange,
  onWatermarkChange,
}: RenderStyleStudioProps) {
  const current: RenderStyleConfig = { ...DEFAULT_RENDER_STYLE, ...(style ?? {}) }
  const activePreset = RENDER_PRESETS.find((item) => item.id === current.preset) ?? RENDER_PRESETS[0]

  const [sampleText, setSampleText] = useState(
    '墙墙投稿！今天傍晚操场边的晚霞太绝了，有没有一起去散步或者打羽毛球的同学呀～\n顺便问一下教学楼三楼失物招领处几点关门？'
  )
  const [commentText, setCommentText] = useState('墙墙小贴士：失物招领处工作日 18:00 关门~')
  const [sampleAnonymous, setSampleAnonymous] = useState(false)
  const [previewUrl, setPreviewUrl] = useState<string | null>(null)
  const [previewLoading, setPreviewLoading] = useState(false)
  const [previewError, setPreviewError] = useState<string | null>(null)
  const [previewNonce, setPreviewNonce] = useState(0)
  const objectUrlRef = useRef<string | null>(null)

  function patchStyle(patch: Partial<RenderStyleConfig>) {
    onChange({ ...current, ...patch })
  }

  function resetColorsToPreset() {
    patchStyle({
      bg_start_color: '',
      bg_end_color: '',
      card_bg_color: '',
      bubble_bg_color: '',
      accent_color: '',
      text_color: '',
      meta_color: '',
    })
  }

  useEffect(() => {
    let cancelled = false
    const controller = new AbortController()
    const timer = window.setTimeout(async () => {
      setPreviewLoading(true)
      setPreviewError(null)
      try {
        const res = await fetch('/api/settings/render-preview', {
          method: 'POST',
          credentials: 'same-origin',
          headers: { 'Content-Type': 'application/json' },
          signal: controller.signal,
          body: JSON.stringify({
            render_style: current,
            watermark_text: watermarkText,
            sample_text: sampleText,
            comment_text: commentText,
            is_anonymous: sampleAnonymous,
            sender_name: '星苒同学',
            user_id: '20260610',
          }),
        })
        if (!res.ok) {
          const text = await res.text().catch(() => '')
          throw new Error(text || `HTTP ${res.status}`)
        }
        const blob = await res.blob()
        if (cancelled) return
        const nextUrl = URL.createObjectURL(blob)
        if (objectUrlRef.current) URL.revokeObjectURL(objectUrlRef.current)
        objectUrlRef.current = nextUrl
        setPreviewUrl(nextUrl)
      } catch (err) {
        if (cancelled || (err as Error).name === 'AbortError') return
        setPreviewError((err as Error).message || '预览渲染失败')
      } finally {
        if (!cancelled) setPreviewLoading(false)
      }
    }, 320)

    return () => {
      cancelled = true
      window.clearTimeout(timer)
      controller.abort()
    }
  }, [
    JSON.stringify(current),
    watermarkText,
    sampleText,
    commentText,
    sampleAnonymous,
    previewNonce,
  ])

  useEffect(() => {
    return () => {
      if (objectUrlRef.current) URL.revokeObjectURL(objectUrlRef.current)
    }
  }, [])

  return (
    <div className="config-subcard render-studio-card">
      <div className="settings-section-head">
        <div>
          <h3>
            <Sparkles size={16} style={{ display: 'inline', marginRight: 6, verticalAlign: '-2px' }} />
            渲染图样式工坊（保存即热更新）
          </h3>
          <p className="field-hint">
            支持一键切换 5 套主题预设与自定义渐变配色、字号、圆角、页脚和水印参数，右侧实时生成真实成图预览。
          </p>
        </div>
        <div className="render-studio-head-actions">
          <Button size="sm" variant="tertiary" onClick={resetColorsToPreset}>
            <RotateCcw size={14} />
            恢复预设配色
          </Button>
          <Button size="sm" variant="secondary" onClick={() => setPreviewNonce((n) => n + 1)}>
            <RefreshCcw size={14} />
            刷新预览
          </Button>
        </div>
      </div>

      <div className="render-preset-grid">
        {RENDER_PRESETS.map((preset) => {
          const active = current.preset === preset.id
          return (
            <button
              key={preset.id}
              type="button"
              className={active ? 'render-preset-chip active' : 'render-preset-chip'}
              onClick={() => patchStyle({ preset: preset.id })}
            >
              <span
                className="render-preset-swatch"
                style={{
                  background: `linear-gradient(135deg, ${preset.bgStart}, ${preset.bgEnd})`,
                  borderColor: preset.accent,
                }}
              >
                <span className="render-preset-dot" style={{ background: preset.accent }} />
              </span>
              <span className="render-preset-meta">
                <strong>{preset.name}</strong>
                <small>{preset.desc}</small>
              </span>
            </button>
          )
        })}
      </div>

      <div className="render-studio-layout">
        <div className="render-studio-controls">
          <div className="render-control-grid">
            <label className="field-stack">
              <span className="field-label">画布宽度 ({current.canvas_width_px}px)</span>
              <input
                type="range"
                min={340}
                max={560}
                step={4}
                value={current.canvas_width_px}
                onChange={(e) => patchStyle({ canvas_width_px: Number(e.target.value) })}
              />
            </label>
            <label className="field-stack">
              <span className="field-label">正文字号 ({current.font_size}px)</span>
              <input
                type="range"
                min={13}
                max={22}
                step={1}
                value={current.font_size}
                onChange={(e) => patchStyle({ font_size: Number(e.target.value) })}
              />
            </label>
            <label className="field-stack">
              <span className="field-label">圆角半径 ({current.card_radius}px)</span>
              <input
                type="range"
                min={0}
                max={24}
                step={1}
                value={current.card_radius}
                onChange={(e) => patchStyle({ card_radius: Number(e.target.value) })}
              />
            </label>
            <label className="field-stack">
              <span className="field-label">
                水印透明度 ({Math.round(current.watermark_opacity * 100)}%)
              </span>
              <input
                type="range"
                min={2}
                max={40}
                step={1}
                value={Math.round(current.watermark_opacity * 100)}
                onChange={(e) => patchStyle({ watermark_opacity: Number(e.target.value) / 100 })}
              />
            </label>
            <label className="field-stack">
              <span className="field-label">水印字号 ({current.watermark_font_size}px)</span>
              <input
                type="range"
                min={16}
                max={64}
                step={2}
                value={current.watermark_font_size}
                onChange={(e) => patchStyle({ watermark_font_size: Number(e.target.value) })}
              />
            </label>
            <label className="field-stack">
              <span className="field-label">水印角度 ({Math.round(current.watermark_angle)}°)</span>
              <input
                type="range"
                min={-60}
                max={60}
                step={2}
                value={Math.round(current.watermark_angle)}
                onChange={(e) => patchStyle({ watermark_angle: Number(e.target.value) })}
              />
            </label>
            <label className="field-stack">
              <span className="field-label">水印间距 ({current.watermark_tile}px)</span>
              <input
                type="range"
                min={140}
                max={480}
                step={10}
                value={current.watermark_tile}
                onChange={(e) => patchStyle({ watermark_tile: Number(e.target.value) })}
              />
            </label>
            <div className="field-stack">
              <span className="field-label">渲染水印文本</span>
              <Input
                value={watermarkText}
                placeholder="例如：竹溪第一建材批发墙"
                onChange={(e) => onWatermarkChange(e.target.value)}
              />
            </div>
          </div>

          <div className="render-color-grid">
            <ColorOverrideField
              label="背景渐变起点"
              value={current.bg_start_color}
              fallback={activePreset.bgStart}
              onChange={(v) => patchStyle({ bg_start_color: v })}
            />
            <ColorOverrideField
              label="背景渐变终点"
              value={current.bg_end_color}
              fallback={activePreset.bgEnd}
              onChange={(v) => patchStyle({ bg_end_color: v })}
            />
            <ColorOverrideField
              label="主卡片底色"
              value={current.card_bg_color}
              fallback={activePreset.cardBg}
              onChange={(v) => patchStyle({ card_bg_color: v })}
            />
            <ColorOverrideField
              label="气泡底色"
              value={current.bubble_bg_color}
              fallback={activePreset.bubbleBg}
              onChange={(v) => patchStyle({ bubble_bg_color: v })}
            />
            <ColorOverrideField
              label="主题强调色"
              value={current.accent_color}
              fallback={activePreset.accent}
              onChange={(v) => patchStyle({ accent_color: v })}
            />
            <ColorOverrideField
              label="正文文字色"
              value={current.text_color}
              fallback={activePreset.text}
              onChange={(v) => patchStyle({ text_color: v })}
            />
            <ColorOverrideField
              label="辅助元信息色"
              value={current.meta_color}
              fallback={activePreset.meta}
              onChange={(v) => patchStyle({ meta_color: v })}
            />
          </div>

          <div className="render-toggle-row">
            <Switch
              size="sm"
              isSelected={current.body_layout === 'bubble'}
              onChange={(value) => patchStyle({ body_layout: value ? 'bubble' : 'editorial' })}
            >
              正文使用浅底气泡框（关则刊物直排）
            </Switch>
            <Switch
              size="sm"
              isSelected={current.show_accent_bar}
              onChange={(value) => patchStyle({ show_accent_bar: value })}
            >
              顶部极细强调线
            </Switch>
            <Switch
              size="sm"
              isSelected={current.show_header_badge}
              onChange={(value) => patchStyle({ show_header_badge: value })}
            >
              右上角实名/匿名微标
            </Switch>
            <Switch
              size="sm"
              isSelected={current.show_footer}
              onChange={(value) => patchStyle({ show_footer: value })}
            >
              底部刊物落款
            </Switch>
          </div>

          <div className="field-stack">
            <span className="field-label">自定义页脚文案（留空默认复用渲染水印文本）</span>
            <Input
              value={current.footer_text}
              placeholder="例如：竹溪第一建材批发墙 · 24小时全自动投稿"
              onChange={(e) => patchStyle({ footer_text: e.target.value })}
            />
          </div>
        </div>

        <div className="render-studio-preview">
          <div className="render-preview-head">
            <strong>实时成图预览</strong>
            <Switch size="sm" isSelected={sampleAnonymous} onChange={setSampleAnonymous}>
              预览匿名态
            </Switch>
          </div>
          <div className="render-preview-stage">
            {previewLoading && !previewUrl ? (
              <Spinner />
            ) : previewError ? (
              <p className="field-hint">{previewError}</p>
            ) : previewUrl ? (
              <img src={previewUrl} alt="渲染样式预览" className="render-preview-img" />
            ) : null}
            {previewLoading && previewUrl ? (
              <span className="render-preview-badge">渲染中...</span>
            ) : null}
          </div>
          <div className="render-preview-inputs">
            <TextArea
              value={sampleText}
              onChange={(e: React.ChangeEvent<HTMLTextAreaElement>) => setSampleText(e.target.value)}
              placeholder="预览投稿正文"
            />
            <Input
              value={commentText}
              onChange={(e) => setCommentText(e.target.value)}
              placeholder="可选：预览审核备注（留空隐藏）"
            />
          </div>
        </div>
      </div>
    </div>
  )
}

function ColorOverrideField({
  label,
  value,
  fallback,
  onChange,
}: {
  label: string
  value: string
  fallback: string
  onChange: (next: string) => void
}) {
  const effective = /^#[0-9a-fA-F]{6}$/.test(value.trim()) ? value.trim() : fallback
  return (
    <div className="render-color-item">
      <span className="field-label">{label}</span>
      <div className="render-color-inputs">
        <input
          type="color"
          className="render-color-picker"
          value={effective}
          onChange={(e) => onChange(e.target.value.toUpperCase())}
        />
        <Input
          value={value}
          placeholder={fallback}
          onChange={(e) => onChange(e.target.value)}
        />
      </div>
    </div>
  )
}

type NoiseFilterPanelProps = {
  filter: NoiseFilterConfig | undefined
  onChange: (next: NoiseFilterConfig) => void
}

export function NoiseFilterPanel({ filter, onChange }: NoiseFilterPanelProps) {
  const current: NoiseFilterConfig = {
    ...DEFAULT_NOISE_FILTER,
    ...(filter ?? {}),
    ignore_keywords: filter?.ignore_keywords ?? DEFAULT_NOISE_FILTER.ignore_keywords,
  }
  const [draftKeyword, setDraftKeyword] = useState('')

  function patch(partial: Partial<NoiseFilterConfig>) {
    onChange({ ...current, ...partial })
  }

  function addKeywords() {
    const incoming = draftKeyword
      .split(/[,，\n]/)
      .map((item) => item.trim())
      .filter(Boolean)
    if (!incoming.length) return
    const next = Array.from(new Set([...current.ignore_keywords, ...incoming]))
    patch({ ignore_keywords: next })
    setDraftKeyword('')
  }

  function removeKeyword(target: string) {
    patch({ ignore_keywords: current.ignore_keywords.filter((item) => item !== target) })
  }

  return (
    <div className="config-subcard noise-filter-card">
      <div className="settings-section-head">
        <div>
          <h3>本地无效消息自动拦截（防审核队列堆压，保存即热更新）</h3>
          <p className="field-hint">
            自动过滤自由私聊中的纯致谢（如“谢谢墙墙”）、纯呼叫（如“墙墙投稿”“在吗”）、纯表情包与纯分享卡片，避免无意义消息堆积进审核队列；带正文或图片的真实投稿不受影响。
          </p>
        </div>
        <Switch
          size="sm"
          isSelected={current.enabled}
          onChange={(value) => patch({ enabled: value })}
        >
          {current.enabled ? '已启用' : '已关闭'}
        </Switch>
      </div>

      <div className="render-toggle-row">
        <Switch
          size="sm"
          isSelected={current.ignore_sticker_only}
          onChange={(value) => patch({ ignore_sticker_only: value })}
        >
          拦截纯表情包消息
        </Switch>
        <Switch
          size="sm"
          isSelected={current.ignore_json_card_only}
          onChange={(value) => patch({ ignore_json_card_only: value })}
        >
          拦截纯分享卡片消息
        </Switch>
        <Button
          size="sm"
          variant="tertiary"
          onClick={() => patch({ ignore_keywords: [...DEFAULT_NOISE_KEYWORDS] })}
        >
          <RotateCcw size={14} />
          恢复默认词库
        </Button>
      </div>

      <div className="field-stack">
        <span className="field-label">拦截关键词（剥离标点/表情后精确匹配整句）</span>
        <div className="noise-keyword-input-row">
          <Input
            value={draftKeyword}
            placeholder="输入词条（可用逗号分隔多个），回车添加"
            onChange={(e) => setDraftKeyword(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault()
                addKeywords()
              }
            }}
          />
          <Button size="sm" variant="secondary" onClick={addKeywords}>
            <Plus size={14} />
            添加
          </Button>
        </div>
        <div className="noise-keyword-list">
          {current.ignore_keywords.map((word) => (
            <Chip key={word} size="sm" variant="soft">
              <span>{word}</span>
              <button
                type="button"
                className="noise-keyword-remove"
                aria-label={`移除 ${word}`}
                onClick={() => removeKeyword(word)}
              >
                <X size={12} />
              </button>
            </Chip>
          ))}
        </div>
      </div>

      <div className="field-stack">
        <span className="field-label">拦截后可选私聊提示语（留空则静默忽略不打扰）</span>
        <Input
          value={current.reply_hint}
          placeholder="例如：如需投稿请发送 #投稿，或直接发送完整稿件内容~"
          onChange={(e) => patch({ reply_hint: e.target.value })}
        />
      </div>
    </div>
  )
}
