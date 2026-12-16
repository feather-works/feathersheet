' Format de data e número como nos relatórios: dd/mm/yyyy, yyyy-mm-dd, hh:mm, porcentagem e zeros à esquerda.
'@espera A1 = t:05/03/2026
'@espera A2 = t:2026-03-05
'@espera A3 = t:14:07
'@espera A4 = t:0007
'@espera A5 = TRUE
'@espera A6 = 2026
Sub Teste()
    Dim d As Date
    d = DateSerial(2026, 3, 5) + TimeSerial(14, 7, 0)
    Range("A1").Value = "t:" & Format(d, "dd/mm/yyyy")
    Range("A2").Value = "t:" & Format(d, "yyyy-mm-dd")
    Range("A3").Value = "t:" & Format(d, "hh:mm")
    Range("A4").Value = "t:" & Format(7, "0000")
    Range("A5").Value = (Format(0.25, "0%") = "25%")
    Range("A6").Value = Year(DateSerial(2026, 12, 31))
End Sub
