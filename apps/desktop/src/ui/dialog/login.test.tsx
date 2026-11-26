// @vitest-environment jsdom
import { OverlaysProvider, useOverlay } from '@overlastic/react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { StrictMode } from 'react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { LoginDialog } from './login'

const mocks = vi.hoisted(() => ({ backendLogin: vi.fn(), toast: vi.fn() }))

vi.mock('@/apis/backend', () => ({ backendLogin: mocks.backendLogin }))
vi.mock('@/utils/toast', () => ({ toast: mocks.toast }))
vi.mock('react-i18next', () => ({ useTranslation: () => ({ t: (key: string) => key }) }))

const USER = { id: 'u1', name: '管理员', email: 'admin@localhost', role: 'admin', status: 'active', group_ids: [] }

function Launcher() {
  const open = useOverlay(LoginDialog)
  function handleOpen() {
    void open().catch(() => {})
  }
  return <button onClick={handleOpen}>Open login</button>
}

let client: QueryClient
const realInvalidate = QueryClient.prototype.invalidateQueries
const invalidate = vi.fn()

async function openDialog() {
  client = new QueryClient({ defaultOptions: { mutations: { retry: false } } })
  invalidate.mockReset()
  invalidate.mockImplementation(args => realInvalidate.call(client, args))
  vi.spyOn(client, 'invalidateQueries').mockImplementation(invalidate)
  render(
    <StrictMode>
      <QueryClientProvider client={client}>
        <OverlaysProvider><Launcher /></OverlaysProvider>
      </QueryClientProvider>
    </StrictMode>,
  )
  fireEvent.click(screen.getByText('Open login'))
  await screen.findByTestId('dsh-login-email')
}

function fill(email: string, password: string) {
  fireEvent.change(screen.getByTestId('dsh-login-email'), { target: { value: email } })
  fireEvent.change(screen.getByTestId('dsh-login-password'), { target: { value: password } })
}

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  mocks.backendLogin.mockReset()
  mocks.toast.mockReset()
})

afterEach(async () => {
  await act(async () => {
    await vi.runOnlyPendingTimersAsync()
  })
  cleanup()
  client.clear()
  vi.restoreAllMocks()
  vi.clearAllTimers()
  vi.useRealTimers()
})

describe('login dialog', () => {
  it('keeps submit disabled until both fields are filled', async () => {
    await openDialog()
    const submit = screen.getByTestId('dsh-login-submit') as HTMLButtonElement
    expect(submit.disabled).toBe(true)
    fill('admin@localhost', '')
    expect(submit.disabled).toBe(true)
    fill('', 'secret')
    expect(submit.disabled).toBe(true)
    fill('admin@localhost', 'secret')
    expect(submit.disabled).toBe(false)
  })

  it('submits the trimmed lowercase email, refreshes the account and closes on success', async () => {
    mocks.backendLogin.mockResolvedValue(USER)
    await openDialog()
    fill('  Admin@Localhost  ', 'secret')
    fireEvent.click(screen.getByTestId('dsh-login-submit'))
    await waitFor(() => {
      expect(mocks.backendLogin).toHaveBeenCalledExactlyOnceWith({ email: 'admin@localhost', password: 'secret' })
    })
    await waitFor(() => {
      expect(invalidate).toHaveBeenCalledWith({ queryKey: ['backend_me'] })
    })
    expect(mocks.toast).toHaveBeenCalledExactlyOnceWith('login.success')
    await vi.waitFor(() => {
      expect(screen.queryByTestId('dsh-login-email')).toBeNull()
    })
  })

  it('submits when Enter is pressed in the password field', async () => {
    mocks.backendLogin.mockResolvedValue(USER)
    await openDialog()
    fill('admin@localhost', 'secret')
    fireEvent.keyDown(screen.getByTestId('dsh-login-password'), { key: 'Enter', code: 'Enter' })
    await waitFor(() => {
      expect(mocks.backendLogin).toHaveBeenCalledExactlyOnceWith({ email: 'admin@localhost', password: 'secret' })
    })
  })

  it.each([
    ['BACKEND_INVALID_CREDENTIALS: 邮箱或密码错误', 'login.invalid_credentials'],
    ['BACKEND_TOO_MANY_ATTEMPTS: 尝试次数过多，请稍后再试', 'login.too_many_attempts'],
    ['BACKEND_REQUEST_FAILED: error sending request', 'login.unreachable'],
    ['BACKEND_HTTP_502', 'login.failed'],
  ])('shows one toast for %s and stays open', async (error, text) => {
    mocks.backendLogin.mockRejectedValue(error)
    await openDialog()
    fill('admin@localhost', 'secret')
    fireEvent.click(screen.getByTestId('dsh-login-submit'))
    await waitFor(() => {
      expect(mocks.backendLogin).toHaveBeenCalledOnce()
    })
    await act(async () => {
      await vi.runOnlyPendingTimersAsync()
    })
    expect(mocks.toast).toHaveBeenCalledExactlyOnceWith(text, { variant: 'danger' })
    expect(screen.getByTestId('dsh-login-email')).toBeTruthy()
  })
})
