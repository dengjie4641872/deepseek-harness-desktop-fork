import type { PropsWithOverlays } from '@overlastic/react'
import type { KeyboardEvent } from 'react'
import { Button, Input, Label, Modal } from '@heroui/react'
import { useDisclosure } from '@overlastic/react'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { backendLogin } from '@/apis/backend'
import { queryKeys } from '@/config/query-keys'
import { toast } from '@/utils/toast'

/** 「登录后台账号」对话框 */
export interface LoginDialogProps extends PropsWithOverlays {}

/** 后台错误码 → 提示文案 key；其余一律走通用失败文案 */
const FAILURE_TEXT = new Map<string, string>([
  ['BACKEND_INVALID_CREDENTIALS', 'login.invalid_credentials'],
  ['BACKEND_TOO_MANY_ATTEMPTS', 'login.too_many_attempts'],
  ['BACKEND_REQUEST_FAILED', 'login.unreachable'],
])

export function LoginDialog(props: LoginDialogProps) {
  // 1. 登录态查询：登录成功后失效，由账号入口重新拉取
  const queryClient = useQueryClient()
  const { t } = useTranslation()

  // 2. 表单输入
  const [email, setEmail] = useState('')
  const [password, setPassword] = useState('')
  const disclosure = useDisclosure({ props })

  // 4. 派生数据：两项都填了才能提交
  const canSubmit = email.trim() !== '' && password !== ''

  // 5. 使用 useMutation 封装登录提交流程
  const { mutate: handleSubmit, isPending: busy } = useMutation({
    mutationFn: () => backendLogin({ email: email.trim().toLowerCase(), password }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.backendMe })
      toast(t('login.success'))
      disclosure.close()
    },
    onError: (error) => {
      const code = String(error).split(':')[0]?.trim() ?? ''
      toast(t(FAILURE_TEXT.get(code) ?? 'login.failed'), { variant: 'danger' })
    },
  })

  function handlePressSubmit() {
    if (!busy && canSubmit)
      handleSubmit()
  }

  function handleKeyDown(event: KeyboardEvent) {
    if (event.key === 'Enter')
      handlePressSubmit()
  }

  return (
    <Modal isOpen={disclosure.visible} onOpenChange={disclosure.cancel}>
      <Modal.Backdrop>
        <Modal.Container size="xs">
          <Modal.Dialog>
            <Modal.CloseTrigger />
            <Modal.Header className="mb-3">
              <Modal.Heading data-testid="dsh-login-heading">{t('login.title')}</Modal.Heading>
            </Modal.Header>
            <Modal.Body className="space-y-3">
              <Label>
                {t('login.email')}
                <Input
                  variant="secondary"
                  className="h-8"
                  data-testid="dsh-login-email"
                  value={email}
                  disabled={busy}
                  autoComplete="email"
                  onChange={e => setEmail(e.target.value)}
                  onKeyDown={handleKeyDown}
                />
              </Label>
              <Label>
                {t('login.password')}
                <Input
                  variant="secondary"
                  className="h-8"
                  data-testid="dsh-login-password"
                  type="password"
                  value={password}
                  disabled={busy}
                  autoComplete="current-password"
                  onChange={e => setPassword(e.target.value)}
                  onKeyDown={handleKeyDown}
                />
              </Label>
            </Modal.Body>
            <Modal.Footer>
              <Button variant="tertiary" isDisabled={busy} onPress={() => disclosure.cancel()}>
                {t('buttons.cancel')}
              </Button>
              <Button
                variant="primary"
                data-testid="dsh-login-submit"
                isDisabled={busy || !canSubmit}
                onPress={handlePressSubmit}
              >
                {t('login.submit')}
              </Button>
            </Modal.Footer>
          </Modal.Dialog>
        </Modal.Container>
      </Modal.Backdrop>
    </Modal>
  )
}
