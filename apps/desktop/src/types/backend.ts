/** 宿主持有的后台账号：`POST /api/auth/v1/login` 与 `GET /me` 的返回体 */
export interface BackendUser {
  id: string
  name: string
  email: string
  role: string
  status: string
  group_ids: string[]
}
