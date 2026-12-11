' Find + FindNext para achar todas as ocorrências de um nome.
' (Sem After, o Excel começa depois da primeira célula: A1 é achada por último.)
'@dados A1 = Maria | 1
'@dados A2 = João | 2
'@dados A3 = Maria | 3
'@dados A4 = Pedro | 4
'@dados A5 = Maria | 5
'@espera D1 = 3
'@espera D2 = 9
'@espera D3 = $A$3
'@espera D4 = TRUE
Sub Teste()
    Dim c As Range, primeiro As String, n As Long, s As Double
    Set c = Range("A1:A5").Find(What:="Maria", LookIn:=xlValues, LookAt:=xlWhole, MatchCase:=False)
    If Not c Is Nothing Then
        primeiro = c.Address
        Do
            n = n + 1
            s = s + c.Offset(0, 1).Value
            Set c = Range("A1:A5").FindNext(c)
        Loop While Not c Is Nothing And c.Address <> primeiro
    End If
    Range("D1").Value = n
    Range("D2").Value = s
    Range("D3").Value = primeiro
    Range("D4").Value = Range("A:A").Find("Ninguém") Is Nothing
End Sub
