import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useForm } from "react-hook-form";
import { Link, useLocation, useNavigate } from "react-router-dom";
import { z } from "zod";

import { setPassword } from "@/api";
import { PageHeading } from "@/components/page-heading";
import { PasswordInput } from "@/components/password-input";
import { ErrorAlert } from "@/components/query-message";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  Form,
  FormControl,
  FormDescription,
  FormField,
  FormItem,
  FormLabel,
  FormMessage,
} from "@/components/ui/form";
import { ROUTES } from "@/routes";

// Must match SetPasswordRequest's validation in the backend. bcrypt only uses
// the first 72 bytes, so the backend refuses longer passwords.
const PASSWORD_MIN = 12;
const PASSWORD_MAX = 72;

const setPasswordFormSchema = z
  .object({
    password: z
      .string()
      .min(PASSWORD_MIN, `Use at least ${PASSWORD_MIN} characters.`)
      .max(PASSWORD_MAX, `Use at most ${PASSWORD_MAX} characters.`),
    confirm_password: z.string(),
  })
  .refine((values) => values.password === values.confirm_password, {
    path: ["confirm_password"],
    message: "The passwords don't match.",
  });

type SetPasswordFormValues = z.infer<typeof setPasswordFormSchema>;

export function SetPasswordPage() {
  const navigate = useNavigate();
  const location = useLocation();

  // The link looks like /set-password#token=...  Everything after # stays in the
  // browser and is never sent to a server, so the token isn't in any access log.
  const [token] = useState(() =>
    new URLSearchParams(location.hash.slice(1)).get("token"),
  );

  // Once read, take the token out of the address bar so it isn't left in the
  // browser history or copied by accident.
  useEffect(() => {
    if (location.hash) {
      navigate(
        { pathname: location.pathname, search: location.search },
        { replace: true },
      );
    }
  }, [location, navigate]);

  const form = useForm<SetPasswordFormValues>({
    resolver: zodResolver(setPasswordFormSchema),
    defaultValues: { password: "", confirm_password: "" },
  });

  const mutation = useMutation({
    mutationFn: (values: SetPasswordFormValues) =>
      setPassword({ token: token ?? "", password: values.password }),
    onSuccess: () => {
      navigate(ROUTES.login, {
        replace: true,
        state: { message: "Your password is set. You can now log in." },
      });
    },
  });

  if (!token) {
    return (
      <>
        <PageHeading title="Set your password" />
        <Card>
          <CardContent className="grid gap-4 pt-6">
            <p className="text-sm">
              This link is invalid or has expired. Ask the person who created your account
              to send you a new one.
            </p>
            <div>
              <Button asChild variant="secondary">
                <Link to={ROUTES.login}>Go to login</Link>
              </Button>
            </div>
          </CardContent>
        </Card>
      </>
    );
  }

  return (
    <>
      <PageHeading
        title="Set your password"
        description="Choose a password to finish setting up your Derbe account."
      />

      <Card>
        <CardContent className="pt-6">
          <Form {...form}>
            <form
              className="grid max-w-2xl gap-5"
              onSubmit={form.handleSubmit((values) => mutation.mutate(values))}
            >
              <FormField
                control={form.control}
                name="password"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>New password</FormLabel>
                    <FormControl>
                      <PasswordInput autoComplete="new-password" {...field} />
                    </FormControl>
                    <FormDescription>
                      {PASSWORD_MIN} to {PASSWORD_MAX} characters.
                    </FormDescription>
                    <FormMessage />
                  </FormItem>
                )}
              />

              <FormField
                control={form.control}
                name="confirm_password"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Re-type new password</FormLabel>
                    <FormControl>
                      <PasswordInput autoComplete="new-password" {...field} />
                    </FormControl>
                    <FormMessage />
                  </FormItem>
                )}
              />

              {mutation.error && <ErrorAlert error={mutation.error} />}

              <div className="flex gap-2">
                <Button type="submit" disabled={mutation.isPending}>
                  {mutation.isPending ? "Saving..." : "Set password"}
                </Button>
              </div>
            </form>
          </Form>
        </CardContent>
      </Card>
    </>
  );
}
