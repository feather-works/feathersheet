' Datas: DateSerial, DateAdd, DateDiff, Year/Month/Day, Weekday e Format.
' (Texto que parece número ou data vira número na célula, como no Excel: Format(…) gravado vira data.)
'@espera A1 = 46112
'@espera A2 = 46081
'@espera A3 = 59
'@espera A4 = 2
'@espera A5 = 2027
'@espera A6 = 7
'@espera A7 = 46053
'@espera A8 = 46053
Sub Teste()
    Dim d As Date, venc As Date
    d = DateSerial(2026, 1, 31)
    Range("A1").Value = Format(DateAdd("m", 2, d), "yyyy-mm-dd")
    Range("A2").Value = Format(DateAdd("m", 1, d), "yyyy-mm-dd")
    venc = DateSerial(2026, 3, 31)
    Range("A3").Value = DateDiff("d", d, venc)
    Range("A4").Value = DateDiff("m", d, venc)
    Range("A5").Value = Year(DateAdd("yyyy", 1, d))
    Range("A6").Value = Weekday(d)
    Range("A7").Value = Format(d, "dd/mm/yyyy")
    Range("A8").Value = CLng(d)
End Sub
