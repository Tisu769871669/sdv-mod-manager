// 组件陈列页（仅开发环境，打开 /#showcase）：展示组件系统里每个组件的每个状态，用来核对一致性。
import { useState, type ReactNode } from "react";
import { Bell, ChevronRight, Download, FolderOpen, Heart, Inbox, Plus, Settings2, Trash2 } from "lucide-react";
import { ConfirmProvider, Drawer, Modal, ModalIcon, Popover, ToastProvider, useToast } from "../components/overlays";
import { ModAvatar } from "../components/ModAvatar";
import {
  Badge,
  Button,
  Card,
  CardHeader,
  Checkbox,
  EmptyState,
  ErrorState,
  Field,
  IconButton,
  Input,
  Kbd,
  ListRow,
  Menu,
  MenuItem,
  MenuSeparator,
  Num,
  ProgressBar,
  RadioRow,
  SearchBox,
  Segmented,
  Select,
  Skeleton,
  Spinner,
  Switch,
  Textarea,
  Tooltip,
  VersionJump,
} from "../components/ui";
import { setAppearance, useAppearance } from "../next/theme";
import { IpcError } from "../lib/tauri-bridge";

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="space-y-4">
      <h2 className="text-title3 text-ink">{title}</h2>
      {children}
    </section>
  );
}
function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-3">
      <span className="w-24 shrink-0 text-caption text-ink-3">{label}</span>
      {children}
    </div>
  );
}

const SUITES = [
  { suite_key: "a", display_name: "Stardew Valley Expanded", category: "[1]SVE", thumbnail_url: null },
  { suite_key: "b", display_name: "复古庭院装饰", category: "[3]家具装饰", thumbnail_url: null },
  { suite_key: "c", display_name: "Content Patcher", category: "[1]前置", thumbnail_url: null },
  { suite_key: "d", display_name: "四季肖像重绘", category: "[1]美化", thumbnail_url: null },
  { suite_key: "e", display_name: "森林巫女", category: "[2]NPC扩充", thumbnail_url: null },
  { suite_key: "f", display_name: "Automate", category: "[1]功能性", thumbnail_url: null },
];

function Inner() {
  const ap = useAppearance();
  const toast = useToast();
  const [sw, setSw] = useState(true);
  const [n, setN] = useState(402);
  const [radio, setRadio] = useState(0);
  const [cb, setCb] = useState(true);
  const [seg, setSeg] = useState<"a" | "b" | "c">("a");
  const [q, setQ] = useState("Automate");
  const [menu, setMenu] = useState(false);
  const [dlg, setDlg] = useState(false);
  const [drawer, setDrawer] = useState(false);
  return (
    <div className="scroll-thin h-screen overflow-y-auto bg-canvas">
      <div className="mx-auto max-w-[1180px] space-y-12 px-10 py-10">
        <header className="flex items-end justify-between">
          <div>
            <p className="text-footnote text-ink-3">开发环境 · 组件陈列</p>
            <h1 className="text-display font-semibold">组件系统</h1>
          </div>
          <Segmented ariaLabel="深浅色" value={ap.resolvedMode} onChange={(v) => setAppearance({ mode: v })} items={[{ value: "light", label: "浅色" }, { value: "dark", label: "深色" }]} />
        </header>

        <Section title="字号阶梯 · 34 / 28 / 22 / 17 / 15 / 14 / 13 / 12">
          <div className="space-y-1">
            <p className="text-display font-semibold">一切就绪，可以开玩了 Display 34</p>
            <p className="text-title1">我的模组 Title 28</p>
            <p className="text-title2">需要处理 Title 22</p>
            <p className="text-title3">Stardew Valley Expanded Title 17</p>
            <p className="text-body">正文 Body 15：最大的星露谷扩展，新增 27 位 NPC。</p>
            <p className="text-callout text-ink-2">Callout 14：按钮与菜单文字</p>
            <p className="text-footnote text-ink-3">Footnote 13：次要说明</p>
            <p className="num text-caption text-ink-3">Caption 12：tabular 0123456789 · 454 个模组</p>
          </div>
        </Section>

        <Section title="颜色">
          <div className="grid grid-cols-6 gap-3 text-caption">
            {[
              ["canvas", "bg-canvas shadow-ring"],
              ["surface", "bg-surface shadow-ring"],
              ["fill", "bg-fill"],
              ["fill-2", "bg-fill-2"],
              ["fill-3", "bg-fill-3"],
              ["sep", "bg-sep"],
              ["ink", "bg-ink"],
              ["ink-2", "bg-ink-2"],
              ["ink-3", "bg-ink-3"],
              ["ink-4", "bg-ink-4"],
              ["accent", "bg-accent"],
              ["accent-soft", "bg-accent-soft"],
              ["danger", "bg-danger"],
              ["warning", "bg-warning"],
              ["success", "bg-success"],
            ].map(([n, c]) => (
              <div key={n}>
                <div className={`h-12 rounded-ctl ${c}`} />
                <p className="mt-1 text-ink-3">{n}</p>
              </div>
            ))}
          </div>
        </Section>

        <Section title="Button">
          {(["primary", "secondary", "tinted", "ghost", "danger", "danger-ghost"] as const).map((v) => (
            <Row key={v} label={v}>
              <Button variant={v} size="sm">
                小按钮
              </Button>
              <Button variant={v} icon={<Download className="size-4" />}>
                默认
              </Button>
              <Button variant={v} size="lg">
                大按钮
              </Button>
              <Button variant={v} loading>
                加载中
              </Button>
              <Button variant={v} disabled>
                禁用
              </Button>
              <Button variant={v} className="ring-2 ring-accent ring-offset-2 ring-offset-canvas">
                焦点
              </Button>
            </Row>
          ))}
          <Row label="icon">
            <IconButton label="设置">
              <Settings2 className="size-4" />
            </IconButton>
            <IconButton label="打开文件夹" size="sm">
              <FolderOpen className="size-4" />
            </IconButton>
            <IconButton label="删除" disabled>
              <Trash2 className="size-4" />
            </IconButton>
            <Tooltip label="这是一个提示">
              <Button variant="secondary">悬停看提示</Button>
            </Tooltip>
          </Row>
        </Section>

        <Section title="Switch · Checkbox · Segmented">
          <Row label="Switch">
            <Switch checked={sw} onChange={setSw} label="开关" />
            <Switch checked={false} onChange={() => undefined} label="关" />
            <Switch checked={false} partial onChange={() => undefined} label="混合态" />
            <Switch checked onChange={() => undefined} busy label="加载中" />
            <Switch checked onChange={() => undefined} disabled label="禁用" />
            <Switch size="sm" checked onChange={() => undefined} label="小" />
            <Switch size="sm" checked={false} partial onChange={() => undefined} label="小混合" />
          </Row>
          <Row label="Checkbox">
            <Checkbox checked={cb} onChange={setCb} label="已选" />
            <Checkbox checked={false} onChange={() => undefined} label="未选" />
            <Checkbox checked={false} indeterminate onChange={() => undefined} label="半选" />
            <Checkbox checked disabled onChange={() => undefined} label="禁用" />
          </Row>
          <Row label="Segmented">
            <Segmented
              ariaLabel="示例"
              value={seg}
              onChange={setSeg}
              items={[
                { value: "a", label: "全部", count: 454 },
                { value: "b", label: "已启用", count: 402 },
                { value: "c", label: "有问题", count: 15, tone: "danger" },
              ]}
            />
            <Segmented size="sm" ariaLabel="小" value="x" onChange={() => undefined} items={[{ value: "x", label: "列表" }, { value: "y", label: "封面" }]} />
          </Row>
        </Section>

        <Section title="Input · SearchBox · Kbd">
          <div className="grid max-w-[720px] grid-cols-2 gap-4">
            <Field label="普通输入" hint="说明文字">
              <Input placeholder="占位文字" />
            </Field>
            <Field label="禁用">
              <Input disabled defaultValue="不能改" />
            </Field>
            <SearchBox value={q} onChange={setQ} placeholder="搜索模组" />
            <SearchBox size="lg" value="" onChange={() => undefined} placeholder="大号搜索框" />
            <Field label="已修改未保存（modified）">
              <Input mono modified defaultValue="D:\Steam\Stardew Valley" />
            </Field>
            <Field label="下拉选择">
              <Select defaultValue="b">
                <option value="a">按名称</option>
                <option value="b">按更新时间</option>
              </Select>
            </Field>
            <Field label="多行文字" className="col-span-2">
              <Textarea rows={2} placeholder="记一句大白话备忘" />
            </Field>
          </div>
          <div className="max-w-[720px] space-y-2" role="radiogroup" aria-label="单选列表">
            <RadioRow checked={radio === 0} onSelect={() => setRadio(0)}>
              <span className="text-callout font-medium text-ink">Automate 2.3.3</span>
              <span className="block text-caption text-ink-3">选中态</span>
            </RadioRow>
            <RadioRow checked={radio === 1} onSelect={() => setRadio(1)}>
              <span className="text-callout font-medium text-ink">Automate 2.3.2</span>
              <span className="block text-caption text-ink-3">未选中</span>
            </RadioRow>
            <RadioRow checked={false} disabled onSelect={() => undefined}>
              <span className="text-callout font-medium text-ink">禁用</span>
            </RadioRow>
          </div>
          <Row label="Kbd">
            <Kbd>Ctrl</Kbd>
            <Kbd>K</Kbd>
            <span className="keycap">F1</span>
            <span className="keycap keycap-danger">P</span>
          </Row>
        </Section>

        <Section title="Badge（只在需要处理时用色）">
          <Row label="tone">
            <Badge>中文模组</Badge>
            <Badge tone="accent">有新版 2.9.1</Badge>
            <Badge tone="danger">缺 2 个前置</Badge>
            <Badge tone="neutral">可能直改了中文</Badge>
            <Badge tone="success">已装好</Badge>
            <Badge tone="danger" dot>
              上次报错
            </Badge>
            <Badge plain>纯文字</Badge>
            <VersionJump from="2.8.0" to="2.9.1" />
          </Row>
        </Section>

        <Section title="Card · ListRow · Menu">
          <div className="grid grid-cols-3 gap-6">
            <Card>
              <CardHeader title="卡片标题" subtitle="多层柔和阴影，不加描边" icon={<Inbox />} />
              <div className="px-5 pb-5 text-footnote text-ink-2">卡片内容</div>
            </Card>
            <Card interactive>
              <CardHeader title="可点击卡片" subtitle="悬停微浮起" />
              <div className="px-5 pb-5 text-footnote text-ink-2">悬停看看</div>
            </Card>
            <div className="card overflow-hidden">
              <ListRow title="Content Patcher" subtitle="前置 · 2.8.0" leading={<ModAvatar suite={SUITES[2]} size="md" />} onClick={() => undefined} />
              <ListRow title="选中的行" subtitle="selected" selected leading={<ModAvatar suite={SUITES[1]} size="md" />} trailing={<Switch size="sm" checked onChange={() => undefined} label="x" />} />
              <ListRow title="普通行" subtitle="hairline 分隔" leading={<ModAvatar suite={SUITES[4]} size="md" />} />
            </div>
          </div>
          <div className="flex gap-6">
            <div className="material-float w-[280px] rounded-card shadow-float">
              <Menu label="示例菜单">
                <MenuItem icon={<Heart />} hint="附加说明">
                  菜单项
                </MenuItem>
                <MenuItem icon={<Bell />} selected>
                  已选中
                </MenuItem>
                <MenuItem icon={<Plus />} disabled>
                  禁用项
                </MenuItem>
                <MenuSeparator />
                <MenuItem icon={<Trash2 />} danger>
                  危险操作
                </MenuItem>
              </Menu>
            </div>
            <div className="relative">
              <Button variant="secondary" onClick={() => setMenu((v) => !v)} iconRight={<ChevronRight className="size-4" />}>
                打开 Popover
              </Button>
              <Popover open={menu} onClose={() => setMenu(false)} className="w-[240px]">
                <Menu>
                  <MenuItem>第一项</MenuItem>
                  <MenuItem>第二项</MenuItem>
                </Menu>
              </Popover>
            </div>
          </div>
        </Section>

        <Section title="Cover（有封面 / 无封面兜底）">
          <div className="grid grid-cols-6 gap-5">
            {SUITES.map((s) => (
              <div key={s.suite_key}>
                <div className="aspect-[16/10] overflow-hidden rounded-card shadow-card">
                  <ModAvatar suite={s} cover />
                </div>
                <p className="mt-2 truncate text-footnote text-ink-2">{s.display_name}</p>
              </div>
            ))}
          </div>
          <Row label="头像尺寸">
            {(["xs", "sm", "md", "lg"] as const).map((z) => (
              <ModAvatar key={z} suite={SUITES[0]} size={z} />
            ))}
          </Row>
        </Section>

        <Section title="Progress · Skeleton · Spinner">
          <div className="grid max-w-[720px] gap-4">
            <ProgressBar value={62} label="进度" />
            <ProgressBar indeterminate label="不确定进度" />
            <ProgressBar value={30} tone="danger" label="危险" />
            <div className="flex items-center gap-4">
              <Skeleton className="size-10 rounded-sm" />
              <div className="flex-1 space-y-2">
                <Skeleton className="h-3.5 w-1/3" />
                <Skeleton className="h-3 w-2/3" />
              </div>
              <Spinner label="正在加载…" />
            </div>
            <Row label="数字变化">
              <span className="text-title2 font-semibold">
                <Num value={n} />
              </span>
              <Button size="sm" onClick={() => setN((v) => v + 1)}>
                +1
              </Button>
            </Row>
          </div>
        </Section>

        <Section title="EmptyState · ErrorState">
          <div className="grid grid-cols-2 gap-6">
            <div className="card">
              <EmptyState icon={<Inbox />} title="没有待安装的压缩包" description="把下载好的压缩包拖进窗口就行" action={<Button variant="primary">选择压缩包</Button>} />
            </div>
            <div className="card">
              <ErrorState error={new IpcError({ error: "IO_ERROR", message: "Mods 文件夹被占用" })} onRetry={() => undefined} fix={{ label: "检查游戏路径", onClick: () => undefined }} />
            </div>
          </div>
          <ErrorState compact error={new Error("示例错误")} title="没读出来" onRetry={() => undefined} />
        </Section>

        <Section title="Dialog · Drawer · Toast">
          <Row label="打开">
            <Button variant="secondary" onClick={() => setDlg(true)}>
              弹窗
            </Button>
            <Button variant="secondary" onClick={() => setDrawer(true)}>
              抽屉
            </Button>
            <Button variant="secondary" onClick={() => toast.push({ tone: "success", title: "已停用：Automate", message: "可以撤销", action: { label: "撤销", onClick: () => undefined } })}>
              成功 toast
            </Button>
            <Button variant="secondary" onClick={() => toast.error("没能安装", new Error("压缩包打不开"))}>
              错误 toast
            </Button>
          </Row>
          {/* 静态样张：陈列截图里直接可见 */}
          <div className="flex items-start gap-6">
            <div className="material-float w-[440px] overflow-hidden rounded-sheet shadow-sheet">
              <div className="flex items-start gap-3 px-6 pt-5 pb-3">
                <ModalIcon>
                  <Trash2 className="size-4" />
                </ModalIcon>
                <div>
                  <p className="text-title3 font-semibold">弹窗标题</p>
                  <p className="mt-0.5 text-footnote text-ink-3">副标题说明</p>
                </div>
              </div>
              <p className="px-6 text-callout text-ink-2">弹窗正文：毛玻璃材质、20 圆角、柔和投影，按钮放右下。</p>
              <div className="flex justify-end gap-2 px-6 pt-4 pb-5">
                <Button variant="secondary">取消</Button>
                <Button variant="primary">确定</Button>
              </div>
            </div>
            <div className="material-float flex w-[340px] items-start gap-3 rounded-card py-3 pr-3 pl-4 shadow-float">
              <span className="mt-0.5 size-[18px] rounded-full bg-success" />
              <div>
                <p className="text-callout font-semibold">已停用：Automate</p>
                <p className="text-footnote text-ink-2">toast 样张</p>
                <span className="mt-2 inline-block rounded-sm bg-fill-2 px-2.5 py-1 text-footnote font-medium text-accent-ink">撤销</span>
              </div>
            </div>
          </div>
        </Section>
      </div>
      <Modal open={dlg} onClose={() => setDlg(false)} title="真正的弹窗" subtitle="Esc 关闭" footer={<Button variant="primary" onClick={() => setDlg(false)}>好的</Button>}>
        <p className="text-callout text-ink-2">内容</p>
      </Modal>
      <Drawer open={drawer} onClose={() => setDrawer(false)}>
        <div className="p-6">
          <p className="text-title2">抽屉</p>
        </div>
      </Drawer>
    </div>
  );
}

export default function Showcase() {
  return (
    <ToastProvider>
      <ConfirmProvider>
        <Inner />
      </ConfirmProvider>
    </ToastProvider>
  );
}
