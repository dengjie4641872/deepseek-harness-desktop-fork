import type { PropsWithOverlays } from '@overlastic/react'
import type { PublishPackage, PublishReport } from '@/types'
import { FolderOpen } from '@gravity-ui/icons'
import { AlertDialog, Button, Description, Input, Spinner } from '@heroui/react'
import { useDisclosure } from '@overlastic/react'
import { useMutation, useQuery } from '@tanstack/react-query'
import { invoke } from '@tauri-apps/api/core'
import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { If } from 'react-if-lite'
import { queryKeys } from '@/config/query-keys'
import { silence } from '@/utils/silence'
import { toast } from '@/utils/toast'

/** 「发布插件到 npm」对话框组件 */
export function PublishPluginDialog(props: PropsWithOverlays) {
  const disclosure = useDisclosure({ props })
  const { t } = useTranslation()

  // 2. 本地用户选择状态
  const [dir, setDir] = useState('')
  const [registry, setRegistry] = useState('')
  const [picking, setPicking] = useState(false)

  // 3. 插件包信息 Query
  const { data: packageInfo, isLoading, error } = useQuery({
    queryKey: queryKeys.pluginPackage(dir),
    queryFn: () => invoke<PublishPackage>('inspect_local_plugin_package', { dir }),
    enabled: Boolean(dir),
    retry: false,
  })

  // 4. 派生数据提取
  const registryValue = registry.trim()
  const registryInvalid = registryValue !== '' && !/^https?:\/\//.test(registryValue)

  async function onPickDir() {
    if (picking)
      return
    setPicking(true)
    try {
      const spec = await invoke<string | null>('pick_local_plugin_dir')
      if (spec != null)
        setDir(spec.replace(/^link:/, ''))
    }
    catch (err) {
      silence(err, '[PublishPluginDialog] pick dir failed')
      toast(t('plugins.local_dir_failed'), { variant: 'danger' })
    }
    finally {
      setPicking(false)
    }
  }

  // 5. 使用 useMutation 封装发布流程
  const { mutate: handlePublish, isPending: busy } = useMutation({
    mutationFn: () => invoke<PublishReport>('publish_local_plugin', {
      dir,
      registry: registryValue === '' ? null : registryValue,
    }),
    onSuccess: ({ name, version }) => {
      toast(t('plugins.publish_success', { name, version }), { variant: 'accent' })
      disclosure.confirm()
    },
    onError: (err) => {
      console.error('[PublishPluginDialog] publish failed:', err)
      toast(t('plugins.publish_failed'), { variant: 'danger', description: String(err) })
    },
  })

  const canSubmit = packageInfo != null && !packageInfo.private && !registryInvalid && !busy

  return (
    <AlertDialog onOpenChange={disclosure.cancel} isOpen={disclosure.visible}>
      <AlertDialog.Backdrop>
        <AlertDialog.Container>
          <AlertDialog.Dialog className="sm:max-w-[480px]">
            <AlertDialog.CloseTrigger />
            <AlertDialog.Header>
              <AlertDialog.Icon status="accent" />
              <AlertDialog.Heading>{t('plugins.publish_title')}</AlertDialog.Heading>
            </AlertDialog.Header>
            <AlertDialog.Body className="space-y-4">
              <p className="text-xs leading-[1.7] text-muted">{t('plugins.publish_hint')}</p>

              {/* 本地插件目录与包信息 */}
              <div className="flex items-center gap-2">
                <Input
                  variant="secondary"
                  className="h-8 flex-1 font-mono text-xs"
                  value={dir}
                  placeholder={t('plugins.publish_dir_empty')}
                  aria-label={t('plugins.publish_pick')}
                  readOnly
                />
                <Button
                  isIconOnly
                  size="sm"
                  variant="tertiary"
                  className="size-8 shrink-0"
                  isDisabled={picking || busy}
                  aria-label={t('plugins.publish_pick')}
                  onPress={() => void onPickDir()}
                >
                  <FolderOpen />
                </Button>
              </div>

              <If cond={Boolean(dir) && isLoading}>
                <div className="flex justify-center py-2">
                  <Spinner size="sm" color="current" />
                </div>
              </If>

              <If cond={error != null}>
                <p className="text-xs text-danger">{t('plugins.publish_inspect_failed')}</p>
              </If>

              <If cond={packageInfo != null}>
                <div className="flex flex-col gap-1">
                  <code className="font-mono text-sm text-ink">
                    {packageInfo?.name}
                    @
                    {packageInfo?.version}
                  </code>
                  <If cond={packageInfo?.private === true}>
                    <p className="text-xs text-danger">{t('plugins.publish_private')}</p>
                  </If>
                </div>
              </If>

              {/* 发布仓库：留空使用本机 npm 配置 */}
              <div className="flex flex-col gap-1">
                <span className="text-xs font-medium text-ink">{t('plugins.publish_registry')}</span>
                <Input
                  variant="secondary"
                  className="h-8 font-mono text-xs"
                  value={registry}
                  placeholder={t('plugins.publish_registry_placeholder')}
                  aria-label={t('plugins.publish_registry')}
                  isDisabled={busy}
                  onChange={event => setRegistry(event.target.value)}
                />
                <If cond={registryInvalid}>
                  <Description className="text-[10px] text-danger">{t('plugins.publish_registry_invalid')}</Description>
                </If>
              </div>
            </AlertDialog.Body>
            <AlertDialog.Footer>
              <Button variant="tertiary" onPress={disclosure.cancel} isDisabled={busy}>
                {t('buttons.cancel')}
              </Button>
              <Button variant="primary" isDisabled={!canSubmit} onPress={() => handlePublish()}>
                <If cond={busy} then={<Spinner size="sm" color="current" />} />
                {t('plugins.publish')}
              </Button>
            </AlertDialog.Footer>
          </AlertDialog.Dialog>
        </AlertDialog.Container>
      </AlertDialog.Backdrop>
    </AlertDialog>
  )
}
