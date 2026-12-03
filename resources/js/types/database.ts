
export type Json = string | number | boolean | null | { [key: string]: Json | undefined } | Json[]

export type Database = {

  "nabe_twitter": {
          Tables: {
            "owner": {
                  Row: {
                    "avatar_key": string | null,"id": string,"passkey": NonNullable<Json>,"singleton": boolean
                  }
                  ComputedFields: never
                  Insert: {
                    "avatar_key"?: string | null,"id": string,"passkey": NonNullable<Json>,"singleton"?: boolean
                  }
                  Update: {
                    "avatar_key"?: string | null,"id"?: string,"passkey"?: NonNullable<Json>,"singleton"?: boolean
                  }
                  Relationships: [

                  ]
                },"passkey_challenges": {
                  Row: {
                    "ceremony": string,"expires_at": string,"id": string,"session_id": string,"state": NonNullable<Json>
                  }
                  ComputedFields: never
                  Insert: {
                    "ceremony": string,"expires_at"?: string,"id": string,"session_id": string,"state": NonNullable<Json>
                  }
                  Update: {
                    "ceremony"?: string,"expires_at"?: string,"id"?: string,"session_id"?: string,"state"?: NonNullable<Json>
                  }
                  Relationships: [

                  ]
                },"post_likes": {
                  Row: {
                    "browser_key": string,"created_at": string,"liked_by_owner": boolean,"post_id": string
                  }
                  ComputedFields: never
                  Insert: {
                    "browser_key": string,"created_at"?: string,"liked_by_owner"?: boolean,"post_id": string
                  }
                  Update: {
                    "browser_key"?: string,"created_at"?: string,"liked_by_owner"?: boolean,"post_id"?: string
                  }
                  Relationships: [
                    {
      foreignKeyName: "post_likes_post_id_fkey"
      columns: ["post_id"]
isOneToOne: false
      referencedRelation: "posts"
      referencedColumns: ["id"]
    }
                  ]
                },"post_replies": {
                  Row: {
                    "author_kind": string,"body": string,"browser_key": string | null,"created_at": string,"display_name": string | null,"hidden_at": string | null,"id": string,"parent_reply_id": string | null,"post_id": string
                  }
                  ComputedFields: never
                  Insert: {
                    "author_kind"?: string,"body": string,"browser_key"?: string | null,"created_at"?: string,"display_name"?: string | null,"hidden_at"?: string | null,"id": string,"parent_reply_id"?: string | null,"post_id": string
                  }
                  Update: {
                    "author_kind"?: string,"body"?: string,"browser_key"?: string | null,"created_at"?: string,"display_name"?: string | null,"hidden_at"?: string | null,"id"?: string,"parent_reply_id"?: string | null,"post_id"?: string
                  }
                  Relationships: [
                    {
      foreignKeyName: "post_replies_post_id_fkey"
      columns: ["post_id"]
isOneToOne: false
      referencedRelation: "posts"
      referencedColumns: ["id"]
    },{
      foreignKeyName: "post_replies_post_id_parent_reply_id_fkey"
      columns: ["post_id","parent_reply_id"]
isOneToOne: false
      referencedRelation: "post_replies"
      referencedColumns: ["post_id","id"]
    }
                  ]
                },"posts": {
                  Row: {
                    "body": string,"created_at": string,"id": string,"image_keys": (string)[]
                  }
                  ComputedFields: never
                  Insert: {
                    "body": string,"created_at"?: string,"id": string,"image_keys": (string)[]
                  }
                  Update: {
                    "body"?: string,"created_at"?: string,"id"?: string,"image_keys"?: (string)[]
                  }
                  Relationships: [

                  ]
                },"reply_likes": {
                  Row: {
                    "browser_key": string,"created_at": string,"liked_by_owner": boolean,"reply_id": string
                  }
                  ComputedFields: never
                  Insert: {
                    "browser_key": string,"created_at"?: string,"liked_by_owner"?: boolean,"reply_id": string
                  }
                  Update: {
                    "browser_key"?: string,"created_at"?: string,"liked_by_owner"?: boolean,"reply_id"?: string
                  }
                  Relationships: [
                    {
      foreignKeyName: "reply_likes_reply_id_fkey"
      columns: ["reply_id"]
isOneToOne: false
      referencedRelation: "post_replies"
      referencedColumns: ["id"]
    }
                  ]
                },"sessions": {
                  Row: {
                    "id": string,"ip_address": string | null,"last_activity": string,"payload": string,"user_agent": string | null,"user_id": string | null
                  }
                  ComputedFields: never
                  Insert: {
                    "id": string,"ip_address"?: string | null,"last_activity": string,"payload": string,"user_agent"?: string | null,"user_id"?: string | null
                  }
                  Update: {
                    "id"?: string,"ip_address"?: string | null,"last_activity"?: string,"payload"?: string,"user_agent"?: string | null,"user_id"?: string | null
                  }
                  Relationships: [

                  ]
                },"turnstile_claims": {
                  Row: {
                    "created_at": string,"token_digest": string
                  }
                  ComputedFields: never
                  Insert: {
                    "created_at"?: string,"token_digest": string
                  }
                  Update: {
                    "created_at"?: string,"token_digest"?: string
                  }
                  Relationships: [

                  ]
                }
          }
          Views: {
            [_ in never]: never
          }
          Functions: {
            [_ in never]: never
          }
          Enums: {
            [_ in never]: never
          }
          CompositeTypes: {
            [_ in never]: never
          }
        }
}

type DatabaseWithoutInternals = Omit<Database, '__InternalSupabase'>

type DefaultSchema = DatabaseWithoutInternals[Extract<keyof Database, "nabe_twitter">]

export type Tables<
  DefaultSchemaTableNameOrOptions extends
    | keyof (DefaultSchema["Tables"] & DefaultSchema["Views"])
    | { schema: keyof DatabaseWithoutInternals },
  TableName extends DefaultSchemaTableNameOrOptions extends {
    schema: keyof DatabaseWithoutInternals
  }
    ? keyof (DatabaseWithoutInternals[DefaultSchemaTableNameOrOptions["schema"]]["Tables"] &
        DatabaseWithoutInternals[DefaultSchemaTableNameOrOptions["schema"]]["Views"])
    : never = never
> = DefaultSchemaTableNameOrOptions extends { schema: keyof DatabaseWithoutInternals }
  ? (DatabaseWithoutInternals[DefaultSchemaTableNameOrOptions["schema"]]["Tables"] &
      DatabaseWithoutInternals[DefaultSchemaTableNameOrOptions["schema"]]["Views"])[TableName] extends {
      Row: infer R
    }
    ? R
    : never
  : DefaultSchemaTableNameOrOptions extends keyof (DefaultSchema["Tables"] & DefaultSchema["Views"])
  ? (DefaultSchema["Tables"] & DefaultSchema["Views"])[DefaultSchemaTableNameOrOptions] extends {
      Row: infer R
    }
    ? R
    : never
  : never

export type TablesInsert<
  DefaultSchemaTableNameOrOptions extends
    | keyof DefaultSchema["Tables"]
    | { schema: keyof DatabaseWithoutInternals },
  TableName extends DefaultSchemaTableNameOrOptions extends {
    schema: keyof DatabaseWithoutInternals
  }
    ? keyof DatabaseWithoutInternals[DefaultSchemaTableNameOrOptions["schema"]]["Tables"]
    : never = never
> = DefaultSchemaTableNameOrOptions extends { schema: keyof DatabaseWithoutInternals }
  ? DatabaseWithoutInternals[DefaultSchemaTableNameOrOptions["schema"]]["Tables"][TableName] extends {
      Insert: infer I
    }
    ? I
    : never
  : DefaultSchemaTableNameOrOptions extends keyof DefaultSchema["Tables"]
  ? DefaultSchema["Tables"][DefaultSchemaTableNameOrOptions] extends {
      Insert: infer I
    }
    ? I
    : never
  : never

export type TablesUpdate<
  DefaultSchemaTableNameOrOptions extends
    | keyof DefaultSchema["Tables"]
    | { schema: keyof DatabaseWithoutInternals },
  TableName extends DefaultSchemaTableNameOrOptions extends {
    schema: keyof DatabaseWithoutInternals
  }
    ? keyof DatabaseWithoutInternals[DefaultSchemaTableNameOrOptions["schema"]]["Tables"]
    : never = never
> = DefaultSchemaTableNameOrOptions extends { schema: keyof DatabaseWithoutInternals }
  ? DatabaseWithoutInternals[DefaultSchemaTableNameOrOptions["schema"]]["Tables"][TableName] extends {
      Update: infer U
    }
    ? U
    : never
  : DefaultSchemaTableNameOrOptions extends keyof DefaultSchema["Tables"]
  ? DefaultSchema["Tables"][DefaultSchemaTableNameOrOptions] extends {
      Update: infer U
    }
    ? U
    : never
  : never

export type Enums<
  DefaultSchemaEnumNameOrOptions extends
    | keyof DefaultSchema["Enums"]
    | { schema: keyof DatabaseWithoutInternals },
  EnumName extends DefaultSchemaEnumNameOrOptions extends {
    schema: keyof DatabaseWithoutInternals
  }
    ? keyof DatabaseWithoutInternals[DefaultSchemaEnumNameOrOptions["schema"]]["Enums"]
    : never = never
> = DefaultSchemaEnumNameOrOptions extends { schema: keyof DatabaseWithoutInternals }
  ? DatabaseWithoutInternals[DefaultSchemaEnumNameOrOptions["schema"]]["Enums"][EnumName]
  : DefaultSchemaEnumNameOrOptions extends keyof DefaultSchema["Enums"]
  ? DefaultSchema["Enums"][DefaultSchemaEnumNameOrOptions]
  : never

export type CompositeTypes<
  PublicCompositeTypeNameOrOptions extends
    | keyof DefaultSchema["CompositeTypes"]
    | { schema: keyof DatabaseWithoutInternals },
  CompositeTypeName extends PublicCompositeTypeNameOrOptions extends {
    schema: keyof DatabaseWithoutInternals
  }
    ? keyof DatabaseWithoutInternals[PublicCompositeTypeNameOrOptions["schema"]]["CompositeTypes"]
    : never = never
> = PublicCompositeTypeNameOrOptions extends { schema: keyof DatabaseWithoutInternals }
  ? DatabaseWithoutInternals[PublicCompositeTypeNameOrOptions["schema"]]["CompositeTypes"][CompositeTypeName]
  : PublicCompositeTypeNameOrOptions extends keyof DefaultSchema["CompositeTypes"]
  ? DefaultSchema["CompositeTypes"][PublicCompositeTypeNameOrOptions]
  : never

export const Constants = {
  "nabe_twitter": {
          Enums: {

          }
        }
} as const
