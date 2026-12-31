import { Pipe, PipeTransform } from "@angular/core";

function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

@Pipe({ name: "formatDate" })
export class FormatDatePipe implements PipeTransform {
  transform(time: number): string {
    const d = new Date(time);
    if (Number.isNaN(d.getTime())) return "";
    return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
  }
}
