import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { format } from "date-fns";
import { CalendarDays, X } from "lucide-react";
import { useEffect, useState } from "react";
import type { DateRange } from "react-day-picker";
import { useForm, useWatch } from "react-hook-form";
import { useNavigate } from "react-router-dom";
import { z } from "zod";
import { addLeaveAttachment, createLeaveRequest } from "@/api";
import type { CurrentUser } from "@/bindings/CurrentUser";
import type { LeaveRequestCreate } from "@/bindings/LeaveRequestCreate";
import type { LeaveTypeResponse } from "@/bindings/LeaveTypeResponse";
import { PageHeading } from "@/components/page-heading";
import { ErrorAlert } from "@/components/query-message";
import { Button } from "@/components/ui/button";
import { Calendar } from "@/components/ui/calendar";
import { Card, CardContent } from "@/components/ui/card";
import {
  Form,
  FormControl,
  FormDescription,
  FormItem,
  FormLabel,
  FormMessage,
  FormField as RHFField,
} from "@/components/ui/form";
import { Label } from "@/components/ui/label";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { formatFileSize, MAX_ATTACHMENTS } from "@/features/leave/attachments";
import {
  AttachmentChooser,
  AttachmentIcon,
} from "@/features/leave/components/attachment-chooser";
import {
  HALF_DAY_OPTIONS,
  SINGLE_DAY_HALF_DAY_OPTIONS,
} from "@/features/leave/constants";
import { halfDayFlags, leaveDuration } from "@/features/leave/leave-requests";
import { parseLocalDate, toDateInputValue } from "@/lib/dates";
import { derbeKeys } from "@/query-keys";
import { ROUTES } from "@/routes";

/** Someone the current user may request leave for. */
export type EmployeeOption = { unid: string; name: string };

/** A chosen file, with a key so React can tell two files with the same name apart. */
type ChosenFile = { key: string; file: File };

const leaveRequestFormSchema = z
  .object({
    employee_unid: z.string().min(1, "Choose an employee."),
    leave_type_id: z.number().int().positive("Choose a leave type."),
    date_from: z.string().min(1, "Choose a start date."),
    date_to: z.string().min(1, "Choose an end date."),
    half_days: z.enum(["full", "first", "last", "both"]),
    notes: z.string(),
  })
  .refine((values) => values.date_to >= values.date_from, {
    path: ["date_to"],
    message: "End date must be on or after start date.",
  });

type LeaveRequestFormValues = z.infer<typeof leaveRequestFormSchema>;

/**
 * The leave request form. Only mounted once everything it needs has loaded,
 * so its defaults go straight into `defaultValues`.
 */
export function LeaveRequestForm({
  currentUser,
  employees,
  leaveTypes,
}: {
  currentUser: CurrentUser;
  employees: EmployeeOption[];
  leaveTypes: LeaveTypeResponse[];
}) {
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const today = toDateInputValue(new Date());
  const todayDate = parseLocalDate(today);

  // If some leave types are marked as defaults, only those are offered here.
  const defaultLeaveTypes = leaveTypes.filter(
    (leaveType) => leaveType.default_in_leave_request,
  );
  const requestableLeaveTypes =
    defaultLeaveTypes.length > 0 ? defaultLeaveTypes : leaveTypes;
  const canChooseEmployee = employees.length > 1;

  const form = useForm<LeaveRequestFormValues>({
    resolver: zodResolver(leaveRequestFormSchema),
    defaultValues: {
      employee_unid: currentUser.unid,
      leave_type_id: requestableLeaveTypes[0]?.id ?? 0,
      date_from: today,
      date_to: today,
      half_days: "full",
      notes: "",
    },
  });
  const { control, setValue } = form;

  const dateFrom = useWatch({ control, name: "date_from" });
  const dateTo = useWatch({ control, name: "date_to" });
  const halfDays = useWatch({ control, name: "half_days" });

  const [datePickerOpen, setDatePickerOpen] = useState(false);
  // The first day clicked since the picker opened, while waiting for an optional second.
  const [rangeStart, setRangeStart] = useState<Date | undefined>();

  // Kept outside react-hook-form: they're uploaded after the request exists, not sent with it.
  const [files, setFiles] = useState<ChosenFile[]>([]);

  // While picking, highlight just the first day; otherwise show what's in the form.
  const selectedRange: DateRange = rangeStart
    ? { from: rangeStart, to: rangeStart }
    : { from: parseLocalDate(dateFrom), to: parseLocalDate(dateTo) };

  const duration = leaveDuration(dateFrom, dateTo, halfDays);
  const isSingleDay = dateFrom === dateTo;
  const availableHalfDayOptions = isSingleDay
    ? SINGLE_DAY_HALF_DAY_OPTIONS
    : HALF_DAY_OPTIONS;

  function setFormDateRange(from: Date, to: Date) {
    setValue("date_from", toDateInputValue(from), {
      shouldDirty: true,
      shouldValidate: true,
    });
    setValue("date_to", toDateInputValue(to), {
      shouldDirty: true,
      shouldValidate: true,
    });
  }

  function handleDayPick(day: Date) {
    if (!rangeStart) {
      // First click: a one-day request for now. Closing the picker keeps it.
      setRangeStart(day);
      setFormDateRange(day, day);
      return;
    }
    // Second click: the same day means one day; an earlier day swaps the ends.
    const [from, to] = day < rangeStart ? [day, rangeStart] : [rangeStart, day];
    setFormDateRange(from, to);
    setRangeStart(undefined);
    setDatePickerOpen(false);
  }

  function handleDatePickerOpenChange(open: boolean) {
    setDatePickerOpen(open);
    setRangeStart(undefined);
  }

  // A single day can't have a half day at both ends, or only at the end.
  useEffect(() => {
    if (!isSingleDay) return;
    if (halfDays === "both") {
      setValue("half_days", "full", { shouldValidate: true });
    } else if (halfDays === "last") {
      setValue("half_days", "first", { shouldValidate: true });
    }
  }, [halfDays, isSingleDay, setValue]);

  const mutation = useMutation({
    mutationFn: async ({
      values,
      files,
    }: {
      values: LeaveRequestFormValues;
      files: File[];
    }) => {
      const request: LeaveRequestCreate = {
        employee_unid: values.employee_unid,
        leave_type_id: values.leave_type_id,
        leave_status: "Pending",
        values: {
          date_from: values.date_from,
          date_to: values.date_to,
          ...halfDayFlags(values.half_days),
        },
        date_requested: new Date().toISOString(),
        date_finalised: null,
        notes: values.notes || null,
      };
      const created = await createLeaveRequest(request);

      // Files can only be attached to a request that exists, so they go up afterwards,
      // one at a time. A failure doesn't undo the request: it's reported on its page.
      const failed: string[] = [];
      for (const file of files) {
        try {
          await addLeaveAttachment(created.id, file);
        } catch (error) {
          const reason = error instanceof Error ? error.message : "Upload failed.";
          failed.push(`"${file.name}": ${reason}`);
        }
      }
      return { created, failed };
    },
    onSuccess: async ({ created, failed }) => {
      await queryClient.invalidateQueries({ queryKey: derbeKeys.myLeaveAll() });
      await queryClient.invalidateQueries({ queryKey: derbeKeys.teamLeave() });
      navigate(
        ROUTES.leaveRequest(created.id),
        failed.length > 0
          ? {
              state: {
                message: `Your request was submitted, but ${
                  failed.length === 1 ? "this file wasn't" : "these files weren't"
                } attached. You can add ${
                  failed.length === 1 ? "it" : "them"
                } below.\n${failed.join("\n")}`,
              },
            }
          : undefined,
      );
    },
  });

  return (
    <>
      <PageHeading title="Leave Request" />
      <Card>
        <CardContent className="pt-6">
          <Form {...form}>
            <form
              className="grid max-w-2xl gap-5"
              autoComplete="off"
              onSubmit={form.handleSubmit((values) =>
                mutation.mutate({ values, files: files.map(({ file }) => file) }),
              )}
            >
              <RHFField
                control={control}
                name="employee_unid"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Employee</FormLabel>
                    <Select
                      value={field.value}
                      onValueChange={field.onChange}
                      disabled={!canChooseEmployee}
                    >
                      <FormControl>
                        <SelectTrigger>
                          <SelectValue placeholder="Select employee" />
                        </SelectTrigger>
                      </FormControl>
                      <SelectContent>
                        {employees.map((employee) => (
                          <SelectItem key={employee.unid} value={employee.unid}>
                            {employee.name}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                    {!canChooseEmployee && (
                      <FormDescription>
                        You can only request leave for yourself.
                      </FormDescription>
                    )}
                    <FormMessage />
                  </FormItem>
                )}
              />

              <RHFField
                control={control}
                name="leave_type_id"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Leave Type</FormLabel>
                    <Select
                      value={field.value > 0 ? String(field.value) : undefined}
                      onValueChange={(value) => field.onChange(Number(value))}
                    >
                      <FormControl>
                        <SelectTrigger>
                          <SelectValue placeholder="Select leave type" />
                        </SelectTrigger>
                      </FormControl>
                      <SelectContent>
                        {requestableLeaveTypes.map((leaveType) => (
                          <SelectItem key={leaveType.id} value={String(leaveType.id)}>
                            {leaveType.name}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                    <FormMessage />
                  </FormItem>
                )}
              />

              <RHFField
                control={control}
                name="date_from"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Date Range</FormLabel>
                    <FormDescription>
                      Click one day, or a first and last day. Click the same day twice for
                      a single day.
                    </FormDescription>
                    <Popover
                      open={datePickerOpen}
                      onOpenChange={handleDatePickerOpenChange}
                    >
                      <FormControl>
                        <PopoverTrigger asChild>
                          <Button
                            ref={field.ref}
                            type="button"
                            variant="outline"
                            aria-invalid={Boolean(
                              form.formState.errors.date_from ||
                                form.formState.errors.date_to,
                            )}
                            className="w-full justify-start text-left font-normal"
                            onBlur={field.onBlur}
                          >
                            <CalendarDays />
                            {isSingleDay
                              ? format(parseLocalDate(dateFrom), "dd/MM/yyyy")
                              : `${format(parseLocalDate(dateFrom), "dd/MM/yyyy")} – ${format(parseLocalDate(dateTo), "dd/MM/yyyy")}`}
                          </Button>
                        </PopoverTrigger>
                      </FormControl>
                      <PopoverContent align="start" className="w-auto p-0">
                        <Calendar
                          mode="range"
                          selected={selectedRange}
                          onSelect={(_range, day) => handleDayPick(day)}
                          disabled={{ before: todayDate }}
                          defaultMonth={parseLocalDate(dateFrom)}
                          autoFocus
                        />
                      </PopoverContent>
                    </Popover>
                    <FormMessage />
                    {form.formState.errors.date_to?.message && (
                      <p className="text-sm font-medium text-destructive" role="alert">
                        {form.formState.errors.date_to.message}
                      </p>
                    )}
                  </FormItem>
                )}
              />

              <RHFField
                control={control}
                name="half_days"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Half Day Options</FormLabel>
                    <FormDescription>
                      {isSingleDay
                        ? "Choose a full day or half day."
                        : "Choose a half day on either end of the request."}
                    </FormDescription>
                    <Select value={field.value} onValueChange={field.onChange}>
                      <FormControl>
                        <SelectTrigger>
                          <SelectValue />
                        </SelectTrigger>
                      </FormControl>
                      <SelectContent>
                        {availableHalfDayOptions.map((option) => (
                          <SelectItem key={option.value} value={option.value}>
                            {option.label}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                    <FormMessage />
                  </FormItem>
                )}
              />

              <div className="rounded-md bg-muted px-3 py-2 text-sm">
                Requested duration:{" "}
                <strong>
                  {duration} {duration === 1 ? "day" : "days"}
                </strong>
              </div>

              <RHFField
                control={control}
                name="notes"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Notes</FormLabel>
                    <FormControl>
                      <Textarea placeholder="Notes..." autoComplete="off" {...field} />
                    </FormControl>
                    <FormDescription>Optional</FormDescription>
                    <FormMessage />
                  </FormItem>
                )}
              />

              <div className="grid gap-2">
                <Label>Attachments</Label>
                {files.length > 0 && (
                  <ul className="grid gap-1">
                    {files.map(({ key, file }) => (
                      <li key={key} className="flex items-center gap-2 text-sm">
                        <AttachmentIcon contentType={file.type} />
                        <span className="truncate">{file.name}</span>
                        <span className="shrink-0 text-muted-foreground">
                          {formatFileSize(file.size)}
                        </span>
                        <Button
                          type="button"
                          size="icon"
                          variant="ghost"
                          className="ml-auto size-7"
                          aria-label={`Remove ${file.name}`}
                          disabled={mutation.isPending}
                          onClick={() =>
                            setFiles((current) =>
                              current.filter((chosen) => chosen.key !== key),
                            )
                          }
                        >
                          <X />
                        </Button>
                      </li>
                    ))}
                  </ul>
                )}
                <AttachmentChooser
                  remaining={MAX_ATTACHMENTS - files.length}
                  disabled={mutation.isPending}
                  onChoose={(chosen) =>
                    setFiles((current) => [
                      ...current,
                      ...chosen.map((file) => ({ key: crypto.randomUUID(), file })),
                    ])
                  }
                />
              </div>

              {mutation.error && <ErrorAlert error={mutation.error} />}

              <div className="flex gap-2">
                <Button
                  type="button"
                  variant="secondary"
                  onClick={() => navigate(ROUTES.myLeave)}
                >
                  Cancel
                </Button>
                <Button
                  type="submit"
                  disabled={
                    mutation.isPending ||
                    duration <= 0 ||
                    requestableLeaveTypes.length === 0
                  }
                >
                  {mutation.isPending
                    ? files.length > 0
                      ? "Submitting and uploading…"
                      : "Submitting…"
                    : "Submit"}
                </Button>
              </div>
            </form>
          </Form>
        </CardContent>
      </Card>
    </>
  );
}
