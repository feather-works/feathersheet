' DateSerial, DateAdd no fim do mês, Weekday, DateDiff e Format de número (o Format usa a vírgula da
' configuração regional, como o Excel num Windows em português).
'@espera A1 = t:28/02/2026
'@espera A2 = 4
'@espera A3 = 349
'@espera A4 = t:1234,50
'@espera A5 = t:26%
'@espera A6 = 2026
'@espera A7 = t:007
Sub Teste()
    Range("A1").Value = "t:" & Format(DateAdd("m", 1, DateSerial(2026, 1, 31)), "dd/mm/yyyy")
    Range("A2").Value = Weekday(DateSerial(2026, 12, 16))
    Range("A3").Value = DateDiff("d", DateSerial(2026, 1, 1), DateSerial(2026, 12, 16))
    Range("A4").Value = "t:" & Format(1234.5, "0.00")
    Range("A5").Value = "t:" & Format(0.256, "0%")
    Range("A6").Value = Year(DateSerial(2026, 12, 16))
    Range("A7").Value = "t:" & Format(7, "000")
End Sub
