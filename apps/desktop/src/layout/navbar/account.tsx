import { Person } from '@gravity-ui/icons'
import { Button, Dropdown } from '@heroui/react'
import { useOverlay } from '@overlastic/react'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { Else, If, Then } from 'react-if-lite'
import { backendLogout, backendMe } from '@/apis/backend'
import { queryKeys } from '@/config/query-keys'
import { LoginDialog } from '@/ui/dialog/login'
import { toast } from '@/utils/toast'

const TRIGGER_CLASS = 'ml-1 h-7 px-1.5 text-[12.5px] gap-1.5'

export function NavbarAccount() {
  // 1. 后台登录态：会话存宿主内存，重启后为空
  const queryClient = useQueryClient()
  const { t } = useTranslation()
  const openLoginDialog = useOverlay(LoginDialog)
  const { data: user } = useQuery({
    queryKey: queryKeys.backendMe,
    queryFn: () => backendMe(),
    staleTime: Number.POSITIVE_INFINITY,
  })

  // 5. 使用 useMutation 封装退出登录流程
  const { mutate: handleLogout, isPending: loggingOut } = useMutation({
    mutationFn: () => backendLogout(),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.backendMe })
    },
    onError: (error) => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.backendMe })
      toast(t('login.logout_failed'), { variant: 'danger', description: String(error) })
    },
  })

  function handleOpenLogin() {
    void openLoginDialog().catch(() => {})
  }

  return (
    <>
      <If cond={user != null}>
        <Then>
          <Dropdown>
            <Button
              variant="ghost"
              size="sm"
              className={TRIGGER_CLASS}
              aria-label={t('login.account')}
              data-testid="dsh-navbar-account"
            >
              <Person />
              {user?.name}
            </Button>
            <Dropdown.Popover className="w-56!">
              <Dropdown.Menu>
                <Dropdown.Item
                  textValue={t('login.logout')}
                  isDisabled={loggingOut}
                  data-testid="dsh-navbar-item-logout"
                  onAction={() => handleLogout()}
                >
                  {t('login.logout')}
                </Dropdown.Item>
              </Dropdown.Menu>
            </Dropdown.Popover>
          </Dropdown>
        </Then>
        <Else>
          <Button
            variant="ghost"
            size="sm"
            className={TRIGGER_CLASS}
            aria-label={t('login.login')}
            data-testid="dsh-navbar-item-login"
            onPress={handleOpenLogin}
          >
            <Person />
            {t('login.login')}
          </Button>
        </Else>
      </If>
    </>
  )
}
